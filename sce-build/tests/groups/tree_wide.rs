// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The checks whose input is the whole tree, which the lane of no path filter runs
//! (scripts/gates/tree-hygiene.sh).

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_declared_attribute_must_reach_the_ir.rs"]
mod a_declared_attribute_must_reach_the_ir;
#[path = "../a_deployment_annotation_is_not_the_document.rs"]
mod a_deployment_annotation_is_not_the_document;
#[path = "../a_documents_tables_are_its_tree_in_document_order.rs"]
mod a_documents_tables_are_its_tree_in_document_order;
#[path = "../a_forge_document_never_declares_one_name_twice.rs"]
mod a_forge_document_never_declares_one_name_twice;
#[path = "../a_line_that_opens_a_block_carries_its_word.rs"]
mod a_line_that_opens_a_block_carries_its_word;
#[path = "../a_machine_whose_state_has_no_bound_is_refused.rs"]
mod a_machine_whose_state_has_no_bound_is_refused;
#[path = "../a_name_the_generated_code_spells_is_a_code_identifier.rs"]
mod a_name_the_generated_code_spells_is_a_code_identifier;
#[path = "../a_page_in_any_shape_normalises_to_the_canonical_one.rs"]
mod a_page_in_any_shape_normalises_to_the_canonical_one;
#[path = "../a_regeneration_removes_what_it_no_longer_writes.rs"]
mod a_regeneration_removes_what_it_no_longer_writes;
#[path = "../a_rendering_reads_back_as_the_same_document.rs"]
mod a_rendering_reads_back_as_the_same_document;
#[path = "../a_rendering_shows_the_literal_the_author_wrote.rs"]
mod a_rendering_shows_the_literal_the_author_wrote;
#[path = "../a_standard_named_in_code_is_one_sce_implements.rs"]
mod a_standard_named_in_code_is_one_sce_implements;
#[path = "../a_template_lists_what_its_unit_names.rs"]
mod a_template_lists_what_its_unit_names;
#[path = "../a_transitions_enabling_events_are_the_rows_its_event_enum_numbers.rs"]
mod a_transitions_enabling_events_are_the_rows_its_event_enum_numbers;
#[path = "../a_tree_that_is_not_committed_is_in_no_commit.rs"]
mod a_tree_that_is_not_committed_is_in_no_commit;
#[path = "../an_action_uses_only_the_fields_its_tag_declares.rs"]
mod an_action_uses_only_the_fields_its_tag_declares;
#[path = "../an_identifier_is_checked_against_the_grammar_w3c_gives_it.rs"]
mod an_identifier_is_checked_against_the_grammar_w3c_gives_it;
#[path = "../an_sce_attribute_nothing_reads_is_refused_not_ignored.rs"]
mod an_sce_attribute_nothing_reads_is_refused_not_ignored;
#[path = "../cli_feature_gating.rs"]
mod cli_feature_gating;
#[path = "../datamodel_read_accessor.rs"]
mod datamodel_read_accessor;
#[path = "../ecma262_scoreboard_contract.rs"]
mod ecma262_scoreboard_contract;
#[path = "../ecmascript_acceptance_parity.rs"]
mod ecmascript_acceptance_parity;
#[path = "../ecmascript_semantics.rs"]
mod ecmascript_semantics;
#[path = "../ffi_header_parity.rs"]
mod ffi_header_parity;
#[path = "../gate_registry_contract.rs"]
mod gate_registry_contract;
#[path = "../integration_stem_registration.rs"]
mod integration_stem_registration;
#[path = "../no_file_keeps_a_copy_of_the_w3c_registry.rs"]
mod no_file_keeps_a_copy_of_the_w3c_registry;
#[path = "../roadmap_marker_gate.rs"]
mod roadmap_marker_gate;
#[path = "../script_engine_census.rs"]
mod script_engine_census;
#[path = "../spec_citations_carry_no_line_numbers.rs"]
mod spec_citations_carry_no_line_numbers;
#[path = "../the_analyzer_declares_which_fields_it_writes.rs"]
mod the_analyzer_declares_which_fields_it_writes;
#[path = "../the_class_walker_runs_as_the_general_interpreter_does.rs"]
mod the_class_walker_runs_as_the_general_interpreter_does;
#[path = "../the_conformance_cmake_route_declares_what_the_generator_plans.rs"]
mod the_conformance_cmake_route_declares_what_the_generator_plans;
#[path = "../the_cpp_rows_are_the_c11_rows.rs"]
mod the_cpp_rows_are_the_c11_rows;
#[path = "../the_effect_plan_does_what_the_class_walker_does.rs"]
mod the_effect_plan_does_what_the_class_walker_does;
#[path = "../workflow_trigger_coverage.rs"]
mod workflow_trigger_coverage;
