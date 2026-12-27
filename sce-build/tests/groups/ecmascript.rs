// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The two data models: how an ECMAScript expression is read and lowered, and what the static one
//! holds.

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_guard_reads_a_field_of_a_composed_record_variable_on_every_lane.rs"]
mod a_guard_reads_a_field_of_a_composed_record_variable_on_every_lane;
#[path = "../a_literal_index_under_a_length_guard_is_proven.rs"]
mod a_literal_index_under_a_length_guard_is_proven;
#[path = "../a_script_body_is_all_of_its_character_data.rs"]
mod a_script_body_is_all_of_its_character_data;
#[path = "../a_static_datamodel_lowers_for_the_interpreter.rs"]
mod a_static_datamodel_lowers_for_the_interpreter;
#[path = "../a_string_and_a_number_concatenate_in_every_backend.rs"]
mod a_string_and_a_number_concatenate_in_every_backend;
#[path = "../assign_attributes_are_checked_as_written.rs"]
mod assign_attributes_are_checked_as_written;
#[path = "../attribute_value_contracts.rs"]
mod attribute_value_contracts;
#[path = "../author_literal_boundaries.rs"]
mod author_literal_boundaries;
#[path = "../donedata_inline_content.rs"]
mod donedata_inline_content;
#[path = "../ecmascript_builtin_vocabulary.rs"]
mod ecmascript_builtin_vocabulary;
#[path = "../ecmascript_identifier_scope.rs"]
mod ecmascript_identifier_scope;
#[path = "../ecmascript_member_access.rs"]
mod ecmascript_member_access;
#[path = "../ecmascript_property_calls.rs"]
mod ecmascript_property_calls;
#[path = "../ecmascript_write_targets.rs"]
mod ecmascript_write_targets;
#[path = "../guard_needs_the_datamodel.rs"]
mod guard_needs_the_datamodel;
#[path = "../script_engine_target_input.rs"]
mod script_engine_target_input;
#[path = "../scxml_guard_analysis.rs"]
mod scxml_guard_analysis;
