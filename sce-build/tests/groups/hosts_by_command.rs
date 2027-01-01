// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A machine and what is around it: its host, the seams it calls, its links, its deployment, its
//! journal and the person it acts for.

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_bare_metal_build_of_the_shared_list_is_refused.rs"]
mod a_bare_metal_build_of_the_shared_list_is_refused;
#[path = "../a_bare_metal_build_with_no_proven_queue_depth_is_refused.rs"]
mod a_bare_metal_build_with_no_proven_queue_depth_is_refused;
#[path = "../a_blob_field_is_bounded_by_name_up_to_its_ceiling.rs"]
mod a_blob_field_is_bounded_by_name_up_to_its_ceiling;
#[path = "../a_call_is_made_for_the_entry_its_session_took_last.rs"]
mod a_call_is_made_for_the_entry_its_session_took_last;
#[path = "../a_change_of_the_shared_list_is_one_event_of_a_known_size.rs"]
mod a_change_of_the_shared_list_is_one_event_of_a_known_size;
#[path = "../a_child_below_one_on_another_partition_is_written_by_that_partition.rs"]
mod a_child_below_one_on_another_partition_is_written_by_that_partition;
#[path = "../a_child_placed_on_another_partition_is_that_partitions_machine.rs"]
mod a_child_placed_on_another_partition_is_that_partitions_machine;
#[path = "../a_deployed_set_places_each_machine_as_generate_places_one.rs"]
mod a_deployed_set_places_each_machine_as_generate_places_one;
#[path = "../a_document_reads_the_person_an_instance_acts_for.rs"]
mod a_document_reads_the_person_an_instance_acts_for;
#[path = "../a_generation_by_a_model_is_a_standard_seam.rs"]
mod a_generation_by_a_model_is_a_standard_seam;
#[path = "../a_host_action_is_handed_what_a_link_s_row_carries.rs"]
mod a_host_action_is_handed_what_a_link_s_row_carries;
#[path = "../a_host_action_is_lent_a_byte_string_and_a_text.rs"]
mod a_host_action_is_lent_a_byte_string_and_a_text;
#[path = "../a_host_action_takes_an_argument_that_may_be_absent.rs"]
mod a_host_action_takes_an_argument_that_may_be_absent;
#[path = "../a_host_duty_is_refused_where_the_machine_is_built.rs"]
mod a_host_duty_is_refused_where_the_machine_is_built;
#[path = "../a_host_effect_per_element_is_a_declared_effect_inside_foreach.rs"]
mod a_host_effect_per_element_is_a_declared_effect_inside_foreach;
#[path = "../a_host_feature_is_a_standard_seam.rs"]
mod a_host_feature_is_a_standard_seam;
#[path = "../a_host_run_result_may_hold_a_field_that_may_be_absent.rs"]
mod a_host_run_result_may_hold_a_field_that_may_be_absent;
#[path = "../a_json_object_of_a_journal_is_the_value_that_went_in.rs"]
mod a_json_object_of_a_journal_is_the_value_that_went_in;
#[path = "../a_log_writes_a_marked_value_as_its_marker.rs"]
mod a_log_writes_a_marked_value_as_its_marker;
#[path = "../a_machine_holds_the_person_where_a_deployment_proves_one.rs"]
mod a_machine_holds_the_person_where_a_deployment_proves_one;
#[path = "../a_machine_reads_the_values_its_deployment_supplies.rs"]
mod a_machine_reads_the_values_its_deployment_supplies;
#[path = "../a_machine_waiting_on_another_session_has_no_save_api.rs"]
mod a_machine_waiting_on_another_session_has_no_save_api;
#[path = "../a_page_is_a_seek_in_the_total_order.rs"]
mod a_page_is_a_seek_in_the_total_order;
#[path = "../a_page_is_sought_by_the_members_of_a_json_object.rs"]
mod a_page_is_sought_by_the_members_of_a_json_object;
#[path = "../a_person_is_revoked_by_the_write_that_says_so.rs"]
mod a_person_is_revoked_by_the_write_that_says_so;
#[path = "../a_seam_has_the_contract_module_tlc_explores.rs"]
mod a_seam_has_the_contract_module_tlc_explores;
#[path = "../a_seam_is_read_as_its_operations_world_and_contracts.rs"]
mod a_seam_is_read_as_its_operations_world_and_contracts;
#[path = "../a_secret_reaches_its_host_only_from_a_marked_place.rs"]
mod a_secret_reaches_its_host_only_from_a_marked_place;
#[path = "../a_session_pulls_into_an_observed_stream.rs"]
mod a_session_pulls_into_an_observed_stream;
#[path = "../a_session_reads_a_page_of_its_journal.rs"]
mod a_session_reads_a_page_of_its_journal;
#[path = "../a_session_says_a_fact_into_its_journal.rs"]
mod a_session_says_a_fact_into_its_journal;
#[path = "../a_sign_in_is_a_standard_seam.rs"]
mod a_sign_in_is_a_standard_seam;
#[path = "../a_standard_refusal_has_no_variant_for_no_refusal.rs"]
mod a_standard_refusal_has_no_variant_for_no_refusal;
#[path = "../a_standard_statechart_that_saves_keeps_its_shape.rs"]
mod a_standard_statechart_that_saves_keeps_its_shape;
#[path = "../a_state_lists_every_blob_it_reaches.rs"]
mod a_state_lists_every_blob_it_reaches;
#[path = "../a_state_takes_a_journal_its_machine_follows.rs"]
mod a_state_takes_a_journal_its_machine_follows;
#[path = "../a_statechart_calls_a_seam.rs"]
mod a_statechart_calls_a_seam;
#[path = "../a_statechart_reads_the_position_its_session_took_in.rs"]
mod a_statechart_reads_the_position_its_session_took_in;
#[path = "../a_typed_host_request_value_is_held_to_its_field.rs"]
mod a_typed_host_request_value_is_held_to_its_field;
#[path = "../an_enum_field_of_a_typed_host_request.rs"]
mod an_enum_field_of_a_typed_host_request;
#[path = "../an_http_api_is_served_by_a_document_that_answers_its_requests.rs"]
mod an_http_api_is_served_by_a_document_that_answers_its_requests;
#[path = "../an_observation_is_said_into_the_stream_its_deployment_names.rs"]
mod an_observation_is_said_into_the_stream_its_deployment_names;
#[path = "../host_processor_declaration.rs"]
mod host_processor_declaration;
#[path = "../mesh_error_format_json.rs"]
mod mesh_error_format_json;
#[path = "../queryables_deploy.rs"]
mod queryables_deploy;
#[path = "../the_standard_host_features_are_one_set.rs"]
mod the_standard_host_features_are_one_set;
