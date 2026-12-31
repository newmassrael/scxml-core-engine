// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the generator writes beside the code: source maps, annotations, the exports of the tree and
//! of the transition table, the diagrams.

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_configured_machine_is_printed_as_tables.rs"]
mod a_configured_machine_is_printed_as_tables;
#[path = "../a_marker_names_where_a_state_was_written.rs"]
mod a_marker_names_where_a_state_was_written;
#[path = "../a_program_that_never_names_the_transition_table_carries_none_of_it.rs"]
mod a_program_that_never_names_the_transition_table_carries_none_of_it;
#[path = "../a_reactive_machine_is_printed_as_one_match.rs"]
mod a_reactive_machine_is_printed_as_one_match;
#[path = "../a_sourcemap_names_where_a_state_was_written.rs"]
mod a_sourcemap_names_where_a_state_was_written;
#[path = "../addr2sce_pc.rs"]
mod addr2sce_pc;
#[path = "../an_ast_export_names_where_a_node_was_written.rs"]
mod an_ast_export_names_where_a_node_was_written;
#[path = "../cli_provenance_roster_wire.rs"]
mod cli_provenance_roster_wire;
#[path = "../conformance_suite_standalone.rs"]
mod conformance_suite_standalone;
#[path = "../diagram_cli.rs"]
mod diagram_cli;
#[path = "../diagram_every_kind.rs"]
mod diagram_every_kind;
#[path = "../forge_ast_export.rs"]
mod forge_ast_export;
#[path = "../sce_annotation_emission.rs"]
mod sce_annotation_emission;
#[path = "../sce_provenance_parse.rs"]
mod sce_provenance_parse;
#[path = "../sourcemap_function_markers.rs"]
mod sourcemap_function_markers;
#[path = "../sourcemap_module_markers.rs"]
mod sourcemap_module_markers;
#[path = "../sourcemap_ownership_walker.rs"]
mod sourcemap_ownership_walker;
#[path = "../the_ast_and_the_sourcemap_carry_each_elements_conditions.rs"]
mod the_ast_and_the_sourcemap_carry_each_elements_conditions;
#[path = "../the_featured_transition_table_derives_each_variant.rs"]
mod the_featured_transition_table_derives_each_variant;
#[path = "../transition_table_closure.rs"]
mod transition_table_closure;
