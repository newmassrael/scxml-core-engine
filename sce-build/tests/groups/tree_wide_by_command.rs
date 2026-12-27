// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The checks whose input is the whole tree and that drive the command, which the lane of no path
//! filter runs (scripts/gates/tree-hygiene.sh).

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_value_written_into_a_string_literal_is_escaped.rs"]
mod a_value_written_into_a_string_literal_is_escaped;
#[path = "../an_scxml_attribute_outside_the_standard_is_refused.rs"]
mod an_scxml_attribute_outside_the_standard_is_refused;
#[path = "../an_scxml_child_outside_its_content_model_is_refused.rs"]
mod an_scxml_child_outside_its_content_model_is_refused;
#[path = "../committed_sourcemap_drift.rs"]
mod committed_sourcemap_drift;
#[path = "../forge_document_name_is_the_stem.rs"]
mod forge_document_name_is_the_stem;
#[path = "../hybrid_stubs_are_written_only_by_the_generator.rs"]
mod hybrid_stubs_are_written_only_by_the_generator;
#[path = "../mesh_rpc_backend_contract.rs"]
mod mesh_rpc_backend_contract;
#[path = "../script_engine_language_parity.rs"]
mod script_engine_language_parity;
#[path = "../sourcemap_symbol_markers.rs"]
mod sourcemap_symbol_markers;
#[path = "../the_bazel_trial_declares_what_the_generator_writes.rs"]
mod the_bazel_trial_declares_what_the_generator_writes;
#[path = "../transition_action_annotations.rs"]
mod transition_action_annotations;
