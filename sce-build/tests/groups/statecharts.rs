// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How a statechart is read, analysed and run.

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_closed_interface_admits_only_declared_events.rs"]
mod a_closed_interface_admits_only_declared_events;
#[path = "../a_data_annotation_is_about_the_data_not_part_of_it.rs"]
mod a_data_annotation_is_about_the_data_not_part_of_it;
#[path = "../a_delegation_is_checked_against_the_document_it_names.rs"]
mod a_delegation_is_checked_against_the_document_it_names;
#[path = "../a_foreign_element_is_not_read_as_scxml.rs"]
mod a_foreign_element_is_not_read_as_scxml;
#[path = "../a_key_written_twice_is_refused.rs"]
mod a_key_written_twice_is_refused;
#[path = "../a_misplaced_sce_element_is_refused_not_ignored.rs"]
mod a_misplaced_sce_element_is_refused_not_ignored;
#[path = "../a_module_parameter_lowers_no_initial_value.rs"]
mod a_module_parameter_lowers_no_initial_value;
#[path = "../a_parameter_is_data_independent_only_where_every_operation_on_it_moves_it.rs"]
mod a_parameter_is_data_independent_only_where_every_operation_on_it_moves_it;
#[path = "../a_parameter_states_the_bound_of_the_value_it_takes.rs"]
mod a_parameter_states_the_bound_of_the_value_it_takes;
#[path = "../a_parameters_bound_is_proposed_from_its_callers.rs"]
mod a_parameters_bound_is_proposed_from_its_callers;
#[path = "../a_single_source_entry_refuses_a_document_carrying_a_child.rs"]
mod a_single_source_entry_refuses_a_document_carrying_a_child;
#[path = "../a_statechart_is_generated_with_no_take_step.rs"]
mod a_statechart_is_generated_with_no_take_step;
#[path = "../a_statechart_reads_a_composed_value_at_any_depth.rs"]
mod a_statechart_reads_a_composed_value_at_any_depth;
#[path = "../a_transition_whose_payload_reads_are_refused_binds_no_event_data.rs"]
mod a_transition_whose_payload_reads_are_refused_binds_no_event_data;
#[path = "../an_annotation_the_model_holds_is_one_every_reader_reaches.rs"]
mod an_annotation_the_model_holds_is_one_every_reader_reaches;
#[path = "../an_attribute_that_changes_a_transition_changes_its_row.rs"]
mod an_attribute_that_changes_a_transition_changes_its_row;
#[path = "../an_attribute_that_changes_an_action_changes_its_row.rs"]
mod an_attribute_that_changes_an_action_changes_its_row;
#[path = "../an_else_branch_is_what_the_else_contains.rs"]
mod an_else_branch_is_what_the_else_contains;
#[path = "../an_event_descriptor_matches_what_the_spec_says_it_matches.rs"]
mod an_event_descriptor_matches_what_the_spec_says_it_matches;
#[path = "../an_existing_predicate_denotes_what_it_did.rs"]
mod an_existing_predicate_denotes_what_it_did;
#[path = "../an_inline_child_document_keeps_the_names_it_inherits.rs"]
mod an_inline_child_document_keeps_the_names_it_inherits;
#[path = "../an_inline_child_that_does_not_parse_refuses_its_parent.rs"]
mod an_inline_child_that_does_not_parse_refuses_its_parent;
#[path = "../an_inline_xml_value_reads_back_as_the_same_element.rs"]
mod an_inline_xml_value_reads_back_as_the_same_element;
#[path = "../dom_read_surface_table.rs"]
mod dom_read_surface_table;
#[path = "../empty_finalize_is_not_an_absent_one.rs"]
mod empty_finalize_is_not_an_absent_one;
#[path = "../every_analyzer_reaches_the_nested_blocks.rs"]
mod every_analyzer_reaches_the_nested_blocks;
#[path = "../foreign_namespace_policy.rs"]
mod foreign_namespace_policy;
#[path = "../scxml_exhaustiveness.rs"]
mod scxml_exhaustiveness;
#[path = "../scxml_reachability.rs"]
mod scxml_reachability;
#[path = "../scxml_references.rs"]
mod scxml_references;
#[path = "../statechart_entry_routes_forge_documents.rs"]
mod statechart_entry_routes_forge_documents;
#[path = "../targetless_eventless_transition_is_selectable.rs"]
mod targetless_eventless_transition_is_selectable;
#[path = "../the_compiled_class_judges_the_timers_a_chart_keeps.rs"]
mod the_compiled_class_judges_the_timers_a_chart_keeps;
#[path = "../the_grammar_accepts_what_the_parser_accepts.rs"]
mod the_grammar_accepts_what_the_parser_accepts;
#[path = "../the_rows_of_a_document_are_read_once.rs"]
mod the_rows_of_a_document_are_read_once;
#[path = "../tick_requirement_reaches_the_consumer.rs"]
mod tick_requirement_reaches_the_consumer;
#[path = "../what_stands_side_by_side_in_a_document_is_no_nesting.rs"]
mod what_stands_side_by_side_in_a_document_is_no_nesting;
