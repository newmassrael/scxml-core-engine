// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The command line itself: its options, its exit statuses, the form of its diagnostics, and that
//! every command judges a document alike.

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_document_is_judged_alike_by_generate_and_by_model.rs"]
mod a_document_is_judged_alike_by_generate_and_by_model;
#[path = "../a_document_read_from_a_pipe_is_read_once.rs"]
mod a_document_read_from_a_pipe_is_read_once;
#[path = "../a_lowering_refusal_names_the_token_it_refuses.rs"]
mod a_lowering_refusal_names_the_token_it_refuses;
#[path = "../an_ecmascript_refusal_names_the_token_it_refuses.rs"]
mod an_ecmascript_refusal_names_the_token_it_refuses;
#[path = "../c11_log_without_script_engine.rs"]
mod c11_log_without_script_engine;
#[path = "../cli_check.rs"]
mod cli_check;
#[path = "../cli_check_cross_doc.rs"]
mod cli_check_cross_doc;
#[path = "../cli_check_generate_parity.rs"]
mod cli_check_generate_parity;
#[path = "../cli_inline_kind_siblings.rs"]
mod cli_inline_kind_siblings;
#[path = "../cli_language_surface.rs"]
mod cli_language_surface;
#[path = "../cli_lint_parity.rs"]
mod cli_lint_parity;
#[path = "../cli_meta_and_workspace_root.rs"]
mod cli_meta_and_workspace_root;
#[path = "../cli_orchestrate_check_parity.rs"]
mod cli_orchestrate_check_parity;
#[path = "../cli_orchestrate_deploy.rs"]
mod cli_orchestrate_deploy;
#[path = "../codec_roles_cli.rs"]
mod codec_roles_cli;
#[path = "../cycle_navigation.rs"]
mod cycle_navigation;
#[path = "../datamodel_attribute_reaches_a_decision.rs"]
mod datamodel_attribute_reaches_a_decision;
#[path = "../declared_cycle.rs"]
mod declared_cycle;
#[path = "../deploy_static_analyzer.rs"]
mod deploy_static_analyzer;
#[path = "../deployment_cli.rs"]
mod deployment_cli;
#[path = "../error_format_json.rs"]
mod error_format_json;
#[path = "../every_kind_example_is_accepted.rs"]
mod every_kind_example_is_accepted;
#[path = "../exit_status_contract.rs"]
mod exit_status_contract;
#[path = "../forge_unknown_callee.rs"]
mod forge_unknown_callee;
#[path = "../forge_unknown_sce_attribute.rs"]
mod forge_unknown_sce_attribute;
#[path = "../forge_unresolved.rs"]
mod forge_unresolved;
#[path = "../generate_with_imports.rs"]
mod generate_with_imports;
#[path = "../inline_content_has_one_reading.rs"]
mod inline_content_has_one_reading;
#[path = "../one_wording_for_an_invoke_expression_failure.rs"]
mod one_wording_for_an_invoke_expression_failure;
#[path = "../path_naming_parity.rs"]
mod path_naming_parity;
#[path = "../reader_names.rs"]
mod reader_names;
