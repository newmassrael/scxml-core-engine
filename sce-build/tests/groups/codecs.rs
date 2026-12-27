// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How a codec is planned, read and written.

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_build_may_cross_an_arm_it_leaves_out.rs"]
mod a_build_may_cross_an_arm_it_leaves_out;
#[path = "../a_bytes_field_is_presented_as_a_run_of_slices.rs"]
mod a_bytes_field_is_presented_as_a_run_of_slices;
#[path = "../a_caller_tag_variant_tells_the_tag_of_its_arm.rs"]
mod a_caller_tag_variant_tells_the_tag_of_its_arm;
#[path = "../a_cbor_codec_entry_holds_a_bounded_list_of_records.rs"]
mod a_cbor_codec_entry_holds_a_bounded_list_of_records;
#[path = "../a_cbor_codec_entry_holds_any_value_of_the_language.rs"]
mod a_cbor_codec_entry_holds_any_value_of_the_language;
#[path = "../a_codec_can_write_one_cbor_map.rs"]
mod a_codec_can_write_one_cbor_map;
#[path = "../a_codec_is_a_message_type.rs"]
mod a_codec_is_a_message_type;
#[path = "../a_codec_is_judged_once_before_its_backend_is_chosen.rs"]
mod a_codec_is_judged_once_before_its_backend_is_chosen;
#[path = "../a_crossing_is_printed_where_it_is_the_smaller.rs"]
mod a_crossing_is_printed_where_it_is_the_smaller;
#[path = "../a_default_arms_pair_holds_its_bodys_whole_tag_on_every_lane.rs"]
mod a_default_arms_pair_holds_its_bodys_whole_tag_on_every_lane;
#[path = "../a_fixed_value_is_written_checked_and_presented_by_no_one.rs"]
mod a_fixed_value_is_written_checked_and_presented_by_no_one;
#[path = "../a_flag_has_an_accessor_where_the_value_holds_its_carrier.rs"]
mod a_flag_has_an_accessor_where_the_value_holds_its_carrier;
#[path = "../a_flag_input_is_as_wide_as_it_declares.rs"]
mod a_flag_input_is_as_wide_as_it_declares;
#[path = "../a_flag_is_read_where_its_carrier_holds_it.rs"]
mod a_flag_is_read_where_its_carrier_holds_it;
#[path = "../a_frame_is_read_through_one_reader_and_answers_once.rs"]
mod a_frame_is_read_through_one_reader_and_answers_once;
#[path = "../a_gate_on_a_flag_of_the_tag_is_held_to_the_arm_on_every_lane.rs"]
mod a_gate_on_a_flag_of_the_tag_is_held_to_the_arm_on_every_lane;
#[path = "../a_gated_arms_fields_may_name_a_build_feature.rs"]
mod a_gated_arms_fields_may_name_a_build_feature;
#[path = "../a_group_is_decoded_where_its_arm_holds_it.rs"]
mod a_group_is_decoded_where_its_arm_holds_it;
#[path = "../a_list_a_group_holds_is_read_off_the_arm_that_holds_it.rs"]
mod a_list_a_group_holds_is_read_off_the_arm_that_holds_it;
#[path = "../a_list_ends_before_a_byte_its_element_does_not_name.rs"]
mod a_list_ends_before_a_byte_its_element_does_not_name;
#[path = "../a_message_whose_arm_the_sender_knows_is_written_by_that_arms_entry.rs"]
mod a_message_whose_arm_the_sender_knows_is_written_by_that_arms_entry;
#[path = "../a_number_past_the_bits_of_its_field_is_refused.rs"]
mod a_number_past_the_bits_of_its_field_is_refused;
#[path = "../a_parent_keeps_the_flag_no_gated_body_says.rs"]
mod a_parent_keeps_the_flag_no_gated_body_says;
#[path = "../a_parent_writes_the_tag_its_catch_all_holds.rs"]
mod a_parent_writes_the_tag_its_catch_all_holds;
#[path = "../a_parent_writes_the_tag_of_the_arm_its_build_crosses.rs"]
mod a_parent_writes_the_tag_of_the_arm_its_build_crosses;
#[path = "../a_peeked_variants_read_is_its_dispatch.rs"]
mod a_peeked_variants_read_is_its_dispatch;
#[path = "../a_read_to_the_end_of_its_frame_is_the_last_read_of_its_value.rs"]
mod a_read_to_the_end_of_its_frame_is_the_last_read_of_its_value;
#[path = "../a_set_reads_the_arms_of_one_shape_by_one_body.rs"]
mod a_set_reads_the_arms_of_one_shape_by_one_body;
#[path = "../a_text_to_the_end_of_its_frame_is_held_to_utf8.rs"]
mod a_text_to_the_end_of_its_frame_is_held_to_utf8;
#[path = "../a_value_constraint_is_refused_by_decode_and_encode.rs"]
mod a_value_constraint_is_refused_by_decode_and_encode;
#[path = "../a_variant_arm_may_name_a_build_feature.rs"]
mod a_variant_arm_may_name_a_build_feature;
#[path = "../a_variant_dispatches_on_its_tag_with_the_excepted_flags_cleared.rs"]
mod a_variant_dispatches_on_its_tag_with_the_excepted_flags_cleared;
#[path = "../a_variant_is_read_after_the_fields_before_it.rs"]
mod a_variant_is_read_after_the_fields_before_it;
#[path = "../a_variant_refuses_the_tags_its_rules_cover.rs"]
mod a_variant_refuses_the_tags_its_rules_cover;
#[path = "../a_view_starts_in_an_arm_that_holds_a_chain.rs"]
mod a_view_starts_in_an_arm_that_holds_a_chain;
#[path = "../an_algorithm_calls_the_decode_and_encode_of_a_codec_it_imports.rs"]
mod an_algorithm_calls_the_decode_and_encode_of_a_codec_it_imports;
#[path = "../an_algorithm_reads_a_field_of_an_element_at_an_index.rs"]
mod an_algorithm_reads_a_field_of_an_element_at_an_index;
#[path = "../an_element_of_a_codec_is_derived_by_declarations_of_one_kind.rs"]
mod an_element_of_a_codec_is_derived_by_declarations_of_one_kind;
#[path = "../an_encoded_length_is_held_to_its_bodys_largest_frame.rs"]
mod an_encoded_length_is_held_to_its_bodys_largest_frame;
#[path = "../arms_that_know_other_identities_are_read_by_one_body.rs"]
mod arms_that_know_other_identities_are_read_by_one_body;
#[path = "../codec_roles.rs"]
mod codec_roles;
#[path = "../encode_plan.rs"]
mod encode_plan;
#[path = "../forge_pseudo_render.rs"]
mod forge_pseudo_render;
