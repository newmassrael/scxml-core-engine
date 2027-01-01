// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A generation as a build step: its plan, its dependency file, its determinism, the trees it
//! writes and the generator a consumer runs it with.

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_rust_library_of_a_document_is_what_the_generator_writes.rs"]
mod a_rust_library_of_a_document_is_what_the_generator_writes;

#[path = "../a_carried_child_the_generator_refuses_refuses_its_parent.rs"]
mod a_carried_child_the_generator_refuses_refuses_its_parent;
#[path = "../a_checkout_without_the_generators_sources_is_served_by_the_linked_generator.rs"]
mod a_checkout_without_the_generators_sources_is_served_by_the_linked_generator;
#[path = "../a_configure_asks_each_plan_once_per_input_state.rs"]
mod a_configure_asks_each_plan_once_per_input_state;
#[path = "../a_declared_tree_reproduces_its_committed_tree.rs"]
mod a_declared_tree_reproduces_its_committed_tree;
#[path = "../a_deployments_verdict_is_given_what_its_units_name.rs"]
mod a_deployments_verdict_is_given_what_its_units_name;
#[path = "../a_document_cannot_make_the_generator_open_a_file_outside_its_folder.rs"]
mod a_document_cannot_make_the_generator_open_a_file_outside_its_folder;
#[path = "../a_document_set_is_given_its_go_module_prefix.rs"]
mod a_document_set_is_given_its_go_module_prefix;
#[path = "../a_downstream_checkout_is_held_to_its_allowlist.rs"]
mod a_downstream_checkout_is_held_to_its_allowlist;
#[path = "../a_generated_cpp_file_holds_the_rule_set.rs"]
mod a_generated_cpp_file_holds_the_rule_set;
#[path = "../a_generator_without_its_templates_is_refused_by_a_diagnostic.rs"]
mod a_generator_without_its_templates_is_refused_by_a_diagnostic;
#[path = "../a_plan_names_the_machine_a_hyphenated_stem_spells.rs"]
mod a_plan_names_the_machine_a_hyphenated_stem_spells;
#[path = "../a_server_program_is_generated_for_its_deployment.rs"]
mod a_server_program_is_generated_for_its_deployment;
#[path = "../a_swift_integration_exemption_still_holds.rs"]
mod a_swift_integration_exemption_still_holds;
#[path = "../a_timed_generation_reports_where_its_time_went.rs"]
mod a_timed_generation_reports_where_its_time_went;
#[path = "../another_repository_builds_through_the_command_line.rs"]
mod another_repository_builds_through_the_command_line;
#[path = "../cli_documented_catalog_paths.rs"]
mod cli_documented_catalog_paths;
#[path = "../cli_generate_w3c_output_dir.rs"]
mod cli_generate_w3c_output_dir;
#[path = "../codegen_depfile_content.rs"]
mod codegen_depfile_content;
#[path = "../codegen_depfile_path_independence.rs"]
mod codegen_depfile_path_independence;
#[path = "../codegen_invocation_determinism.rs"]
mod codegen_invocation_determinism;
#[path = "../codegen_smoke.rs"]
mod codegen_smoke;
#[path = "../configure_plans_are_kept_and_asked_together.rs"]
mod configure_plans_are_kept_and_asked_together;
#[path = "../feature_selection.rs"]
mod feature_selection;
#[path = "../generated_cpp_is_formatted_by_the_pinned_tool.rs"]
mod generated_cpp_is_formatted_by_the_pinned_tool;
#[path = "../generation_can_assert_its_output_unchanged.rs"]
mod generation_can_assert_its_output_unchanged;
#[path = "../generation_can_be_planned.rs"]
mod generation_can_be_planned;
#[path = "../no_std_doc_preservation.rs"]
mod no_std_doc_preservation;
#[path = "../one_generation_judges_each_algorithm_once.rs"]
mod one_generation_judges_each_algorithm_once;
#[path = "../one_generation_parses_each_document_once.rs"]
mod one_generation_parses_each_document_once;
#[path = "../the_generator_names_no_machine_that_built_it.rs"]
mod the_generator_names_no_machine_that_built_it;
#[path = "../the_source_hash_command_prints_what_generation_writes.rs"]
mod the_source_hash_command_prints_what_generation_writes;
