// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a set of codecs shares: the chains its readers admit, the bodies read out of line, the arms
//! a build leaves out.

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_batch_is_read_one_record_at_a_time.rs"]
mod a_batch_is_read_one_record_at_a_time;
#[path = "../a_body_read_is_out_of_line_where_its_set_reads_it_twice.rs"]
mod a_body_read_is_out_of_line_where_its_set_reads_it_twice;
#[path = "../a_body_write_is_out_of_line_where_its_set_writes_it_twice.rs"]
mod a_body_write_is_out_of_line_where_its_set_writes_it_twice;
#[path = "../a_build_limit_is_fixed_by_the_build_that_compiles_the_tree.rs"]
mod a_build_limit_is_fixed_by_the_build_that_compiles_the_tree;
#[path = "../a_chain_is_admitted_by_a_set_its_reader_chooses.rs"]
mod a_chain_is_admitted_by_a_set_its_reader_chooses;
#[path = "../a_chain_is_named_to_its_hook_by_a_number_of_its_set.rs"]
mod a_chain_is_named_to_its_hook_by_a_number_of_its_set;
#[path = "../a_chain_is_read_by_one_routine_and_a_body_by_its_own_function.rs"]
mod a_chain_is_read_by_one_routine_and_a_body_by_its_own_function;
#[path = "../a_chain_is_scanned_by_one_routine_over_its_rule_as_data.rs"]
mod a_chain_is_scanned_by_one_routine_over_its_rule_as_data;
#[path = "../a_chain_states_which_entries_it_admits.rs"]
mod a_chain_states_which_entries_it_admits;
#[path = "../a_codec_embed_is_bounded_by_a_length_every_frame_carries.rs"]
mod a_codec_embed_is_bounded_by_a_length_every_frame_carries;
#[path = "../a_codec_read_where_it_lies_is_written_from_its_source.rs"]
mod a_codec_read_where_it_lies_is_written_from_its_source;
#[path = "../a_codec_set_is_checked_whole_before_anything_is_written.rs"]
mod a_codec_set_is_checked_whole_before_anything_is_written;
#[path = "../a_codecs_parts_hold_the_least_value_the_build_decides.rs"]
mod a_codecs_parts_hold_the_least_value_the_build_decides;
#[path = "../a_codecs_size_is_the_sum_of_its_fields_widths.rs"]
mod a_codecs_size_is_the_sum_of_its_fields_widths;
#[path = "../a_cold_body_reads_and_writes_its_fields_out_of_line.rs"]
mod a_cold_body_reads_and_writes_its_fields_out_of_line;
#[path = "../a_cold_codec_is_a_table_only_where_its_table_is_the_smaller.rs"]
mod a_cold_codec_is_a_table_only_where_its_table_is_the_smaller;
#[path = "../a_consumers_value_reaches_the_encode_through_the_parts_it_fills.rs"]
mod a_consumers_value_reaches_the_encode_through_the_parts_it_fills;
#[path = "../a_gate_is_a_formula_of_flags_inputs_and_comparisons.rs"]
mod a_gate_is_a_formula_of_flags_inputs_and_comparisons;
#[path = "../a_set_prints_an_admission_its_chains_state_alike_once.rs"]
mod a_set_prints_an_admission_its_chains_state_alike_once;
#[path = "../a_set_reads_the_views_of_one_shape_by_one_body.rs"]
mod a_set_reads_the_views_of_one_shape_by_one_body;
#[path = "../a_set_writes_the_heads_of_one_shape_by_one_body.rs"]
mod a_set_writes_the_heads_of_one_shape_by_one_body;
#[path = "../a_value_answers_the_entries_of_a_chain_a_group_holds.rs"]
mod a_value_answers_the_entries_of_a_chain_a_group_holds;
#[path = "../a_view_shows_each_chain_entry_to_its_hook.rs"]
mod a_view_shows_each_chain_entry_to_its_hook;
