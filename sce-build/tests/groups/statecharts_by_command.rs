// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a statechart holds, sends and answers through the command: its variables, its payloads, its
//! lists and records.

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_call_that_writes_a_map_in_place_is_a_statement_the_checker_judges.rs"]
mod a_call_that_writes_a_map_in_place_is_a_statement_the_checker_judges;
#[path = "../a_compiled_machine_at_rest_is_printed_as_a_small_value_or_says_why_not.rs"]
mod a_compiled_machine_at_rest_is_printed_as_a_small_value_or_says_why_not;
#[path = "../a_compiled_machine_is_printed_with_its_slots_and_its_in_answers.rs"]
mod a_compiled_machine_is_printed_with_its_slots_and_its_in_answers;
#[path = "../a_deployment_lets_a_view_be_read_by_pages.rs"]
mod a_deployment_lets_a_view_be_read_by_pages;
#[path = "../a_foreach_walks_a_list_variable.rs"]
mod a_foreach_walks_a_list_variable;
#[path = "../a_generated_rust_statechart_is_clean_under_the_index_and_arithmetic_lints.rs"]
mod a_generated_rust_statechart_is_clean_under_the_index_and_arithmetic_lints;
#[path = "../a_guard_reading_untyped_event_data_is_refused.rs"]
mod a_guard_reading_untyped_event_data_is_refused;
#[path = "../a_list_holds_a_record_that_holds_a_list.rs"]
mod a_list_holds_a_record_that_holds_a_list;
#[path = "../a_list_holds_records.rs"]
mod a_list_holds_records;
#[path = "../a_list_that_may_be_absent_is_walked_by_its_present_value_on_every_lane.rs"]
mod a_list_that_may_be_absent_is_walked_by_its_present_value_on_every_lane;
#[path = "../a_machine_holds_a_view.rs"]
mod a_machine_holds_a_view;
#[path = "../a_map_type_is_read_and_refused_by_name_where_it_is_not_lowered.rs"]
mod a_map_type_is_read_and_refused_by_name_where_it_is_not_lowered;
#[path = "../a_map_variable_is_judged_by_the_checker_and_generated_by_the_lanes_that_lower_it.rs"]
mod a_map_variable_is_judged_by_the_checker_and_generated_by_the_lanes_that_lower_it;
#[path = "../a_payload_holds_an_enum_field.rs"]
mod a_payload_holds_an_enum_field;
#[path = "../a_payload_is_a_record_of_its_schema.rs"]
mod a_payload_is_a_record_of_its_schema;
#[path = "../a_payload_is_read_only_where_a_schema_declares_it.rs"]
mod a_payload_is_read_only_where_a_schema_declares_it;
#[path = "../a_pulled_change_holds_a_json_object.rs"]
mod a_pulled_change_holds_a_json_object;
#[path = "../a_record_holds_an_enum_field.rs"]
mod a_record_holds_an_enum_field;
#[path = "../a_record_variable_that_holds_a_composition_is_built_where_it_is_declared.rs"]
mod a_record_variable_that_holds_a_composition_is_built_where_it_is_declared;
#[path = "../a_refused_pair_of_a_content_record_names_the_content.rs"]
mod a_refused_pair_of_a_content_record_names_the_content;
#[path = "../a_reply_names_the_request_it_answers.rs"]
mod a_reply_names_the_request_it_answers;
#[path = "../a_send_carries_a_whole_record_as_its_content.rs"]
mod a_send_carries_a_whole_record_as_its_content;
#[path = "../a_send_content_is_read_by_its_data_model.rs"]
mod a_send_content_is_read_by_its_data_model;
#[path = "../a_send_idlocation_hands_a_distinct_id_for_each_execution.rs"]
mod a_send_idlocation_hands_a_distinct_id_for_each_execution;
#[path = "../a_send_is_held_to_the_schema_its_receiver_reads.rs"]
mod a_send_is_held_to_the_schema_its_receiver_reads;
#[path = "../a_sorted_map_runs_on_the_interpreter_as_it_does_on_rust.rs"]
mod a_sorted_map_runs_on_the_interpreter_as_it_does_on_rust;
#[path = "../a_statechart_calls_the_forge_kinds_that_are_functions.rs"]
mod a_statechart_calls_the_forge_kinds_that_are_functions;
#[path = "../a_statechart_crosses_an_optional_enum_slot_of_a_call.rs"]
mod a_statechart_crosses_an_optional_enum_slot_of_a_call;
#[path = "../a_statechart_hands_a_record_that_holds_a_json_object.rs"]
mod a_statechart_hands_a_record_that_holds_a_json_object;
#[path = "../a_statechart_holds_a_json_object_of_no_schema.rs"]
mod a_statechart_holds_a_json_object_of_no_schema;
#[path = "../a_statechart_prints_a_value_of_a_schema_as_json.rs"]
mod a_statechart_prints_a_value_of_a_schema_as_json;
#[path = "../a_statechart_reads_a_page_of_a_view_it_holds.rs"]
mod a_statechart_reads_a_page_of_a_view_it_holds;
#[path = "../a_statechart_reads_its_inputs_and_the_turns_instant.rs"]
mod a_statechart_reads_its_inputs_and_the_turns_instant;
#[path = "../a_statechart_sends_a_composed_value_by_its_name.rs"]
mod a_statechart_sends_a_composed_value_by_its_name;
#[path = "../a_states_data_is_read_as_the_documents.rs"]
mod a_states_data_is_read_as_the_documents;
#[path = "../a_static_datamodel_holds_every_variable_to_a_type.rs"]
mod a_static_datamodel_holds_every_variable_to_a_type;
#[path = "../a_static_log_shows_a_value_every_target_writes.rs"]
mod a_static_log_shows_a_value_every_target_writes;
#[path = "../a_static_machine_reads_no_event_metadata.rs"]
mod a_static_machine_reads_no_event_metadata;
#[path = "../a_union_crosses_a_statechart_call_case_by_case.rs"]
mod a_union_crosses_a_statechart_call_case_by_case;
#[path = "../a_value_that_leaves_a_machine_does_not_depend_on_a_filtered_table.rs"]
mod a_value_that_leaves_a_machine_does_not_depend_on_a_filtered_table;
#[path = "../a_view_is_answered_by_its_plan.rs"]
mod a_view_is_answered_by_its_plan;
#[path = "../an_enum_field_beside_a_composed_field_is_a_value_of_its_enum.rs"]
mod an_enum_field_beside_a_composed_field_is_a_value_of_its_enum;
#[path = "../an_enum_is_read_as_its_number_and_back.rs"]
mod an_enum_is_read_as_its_number_and_back;
#[path = "../an_enum_variable_holds_a_variant_of_its_enum.rs"]
mod an_enum_variable_holds_a_variant_of_its_enum;
#[path = "../an_event_field_of_any_type_is_refused_by_name_where_it_is_not_lowered.rs"]
mod an_event_field_of_any_type_is_refused_by_name_where_it_is_not_lowered;
#[path = "../an_open_value_bounds_a_statechart_variable.rs"]
mod an_open_value_bounds_a_statechart_variable;
#[path = "../an_optional_record_is_held_read_and_written_where_proven.rs"]
mod an_optional_record_is_held_read_and_written_where_proven;
#[path = "../an_optional_value_is_declared_by_its_type.rs"]
mod an_optional_value_is_declared_by_its_type;
#[path = "../an_optional_value_is_tested_read_and_compared.rs"]
mod an_optional_value_is_tested_read_and_compared;
