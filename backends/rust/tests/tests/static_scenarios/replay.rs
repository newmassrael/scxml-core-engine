// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The scenarios of datamodel="sce-static" (docs/SCE_ACCEPTED_SUBSET.md §2.15),
// each replayed on a machine of `tree`, the module of the tree
// `rust-static-datamodel` the including driver names: `static_datamodel`, the
// machines that keep their collections in themselves (`Inline`), in
// tests/static_scenarios.rs, and `static_datamodel_ap`, the same machines
// generated for a machine of `platform.class: ap` (`Heap`), in
// tests/static_scenarios_ap.rs (docs/adr/0086, section 16.3). A scenario is
// one answer for both: the storage decides where a collection keeps its
// elements and never what the machine holds.
//
// A machine replayed with a host the replay crate records for it is of
// `scenarios_tree` under either driver, the machines that keep their
// collections in themselves: the recording is written over their types.

use sce_rust_runtime::{Engine, SceClock};
use sce_rust_scenarios::{hosts, replay, replay_with_host, replay_with_hosts, Hosts};
use tree::linkstate_interest_sm::{LinkstateInterestPersist, LinkstateInterestPolicy};
use tree::record_list_parent_sm::{RecordListParentPersist, RecordListParentPolicy};
use tree::static_block_ends_list_sm::{StaticBlockEndsListPersist, StaticBlockEndsListPolicy};
use tree::static_block_ends_sm::{StaticBlockEndsPersist, StaticBlockEndsPolicy};
use tree::static_bytes_sm::{StaticBytesPersist, StaticBytesPolicy};
use tree::static_bytes_wire_sm::{StaticBytesWirePersist, StaticBytesWirePolicy};
use tree::static_cancel_expr_sm::{StaticCancelExprPersist, StaticCancelExprPolicy};
use tree::static_composed_content_sm::{StaticComposedContentPersist, StaticComposedContentPolicy};
use tree::static_composed_payload_sm::{StaticComposedPayloadPersist, StaticComposedPayloadPolicy};
use tree::static_composed_relay_sm::{StaticComposedRelayPersist, StaticComposedRelayPolicy};
use tree::static_counter_sm::{StaticCounterPersist, StaticCounterPolicy};
use tree::static_deployed_table_sm::{
    StaticDeployedTableDeployment, StaticDeployedTablePersist, StaticDeployedTablePolicy,
};
use tree::static_deployment_sm::{
    StaticDeploymentDeployment, StaticDeploymentPersist, StaticDeploymentPolicy,
};
use tree::static_donedata_content_sm::{StaticDonedataContentPersist, StaticDonedataContentPolicy};
use tree::static_donedata_record_sm::{StaticDonedataRecordPersist, StaticDonedataRecordPolicy};
use tree::static_donedata_sm::{StaticDonedataPersist, StaticDonedataPolicy};
use tree::static_enum_number_sm::{StaticEnumNumberPersist, StaticEnumNumberPolicy};
use tree::static_enum_sm::{StaticEnumPersist, StaticEnumPolicy};
use tree::static_event_arrival_sm::{StaticEventArrivalPersist, StaticEventArrivalPolicy};
use tree::static_event_wildcard_sm::{StaticEventWildcardPersist, StaticEventWildcardPolicy};
use tree::static_foreach_sm::{StaticForeachPersist, StaticForeachPolicy};
use tree::static_forge_calls_sm::{StaticForgeCallsPersist, StaticForgeCallsPolicy};
use tree::static_history_sm::{StaticHistoryPersist, StaticHistoryPolicy};
use tree::static_invoke_channels_sm::{StaticInvokeChannelsPersist, StaticInvokeChannelsPolicy};
use tree::static_invoke_optional_sm::{StaticInvokeOptionalPersist, StaticInvokeOptionalPolicy};
use tree::static_invoke_params_sm::{StaticInvokeParamsPersist, StaticInvokeParamsPolicy};
use tree::static_invoke_sm::{StaticInvokePersist, StaticInvokePolicy};
use tree::static_invoke_string_sm::{StaticInvokeStringPersist, StaticInvokeStringPolicy};
use tree::static_invoke_tree_sm::{StaticInvokeTreePersist, StaticInvokeTreePolicy};
use tree::static_json_object_sm::{StaticJsonObjectPersist, StaticJsonObjectPolicy};
use tree::static_json_object_union_sm::{
    StaticJsonObjectUnionPersist, StaticJsonObjectUnionPolicy,
};
use tree::static_lift_list_sm::{StaticLiftListPersist, StaticLiftListPolicy};
use tree::static_lift_sm::{StaticLiftPersist, StaticLiftPolicy};
use tree::static_lift_version_sm::{StaticLiftVersionPersist, StaticLiftVersionPolicy};
use tree::static_list_assign_sm::{StaticListAssignPersist, StaticListAssignPolicy};
use tree::static_list_call_sm::{StaticListCallPersist, StaticListCallPolicy};
use tree::static_list_index_sm::{StaticListIndexPersist, StaticListIndexPolicy};
use tree::static_list_sm::{StaticListPersist, StaticListPolicy};
use tree::static_list_text_sm::{StaticListTextPersist, StaticListTextPolicy};
use tree::static_map_composite_key_sm::{
    StaticMapCompositeKeyPersist, StaticMapCompositeKeyPolicy,
};
use tree::static_map_full_sm::{StaticMapFullPersist, StaticMapFullPolicy};
use tree::static_map_key_order_lent_sm::{
    StaticMapKeyOrderLentPersist, StaticMapKeyOrderLentPolicy,
};
use tree::static_map_key_order_sm::{StaticMapKeyOrderPersist, StaticMapKeyOrderPolicy};
use tree::static_map_list_sm::{StaticMapListPersist, StaticMapListPolicy};
use tree::static_map_nested_sm::{StaticMapNestedPersist, StaticMapNestedPolicy};
use tree::static_map_order_sm::{StaticMapOrderPersist, StaticMapOrderPolicy};
use tree::static_map_record_list_sm::{StaticMapRecordListPersist, StaticMapRecordListPolicy};
use tree::static_map_record_map_sm::{StaticMapRecordMapPersist, StaticMapRecordMapPolicy};
use tree::static_map_record_sm::{StaticMapRecordPersist, StaticMapRecordPolicy};
use tree::static_map_returned_sm::{StaticMapReturnedPersist, StaticMapReturnedPolicy};
use tree::static_map_sm::{StaticMapPersist, StaticMapPolicy};
use tree::static_map_take_sm::{StaticMapTakePersist, StaticMapTakePolicy};
use tree::static_code_bits_sm::{StaticCodeBitsPersist, StaticCodeBitsPolicy};
use tree::static_whole_field_sm::{StaticWholeFieldPersist, StaticWholeFieldPolicy};
use tree::static_open_frames_sm::{
    StaticOpenFramesOpen, StaticOpenFramesPersist, StaticOpenFramesPolicy,
};
use tree::static_optional_list_payload_sm::{
    StaticOptionalListPayloadPersist, StaticOptionalListPayloadPolicy,
};
use tree::static_optional_record_sm::{StaticOptionalRecordPersist, StaticOptionalRecordPolicy};
use tree::static_optional_sm::{StaticOptionalPersist, StaticOptionalPolicy};
use tree::static_optional_widened_sm::{StaticOptionalWidenedPersist, StaticOptionalWidenedPolicy};
use tree::static_overflow_sm::{StaticOverflowPersist, StaticOverflowPolicy};
use tree::static_payload_bytes_sm::{StaticPayloadBytesPersist, StaticPayloadBytesPolicy};
use tree::static_payload_enum_grown_sm::{
    StaticPayloadEnumGrownPersist, StaticPayloadEnumGrownPolicy,
};
use tree::static_payload_enum_sm::{StaticPayloadEnumPersist, StaticPayloadEnumPolicy};
use tree::static_payload_relay_sm::{StaticPayloadRelayPersist, StaticPayloadRelayPolicy};
use tree::static_payload_sm::{StaticPayloadPersist, StaticPayloadPolicy};
use tree::static_print_sm::{StaticPrintPersist, StaticPrintPolicy};
use tree::static_real32_sm::{StaticReal32Persist, StaticReal32Policy};
use tree::static_real_sm::{StaticRealPersist, StaticRealPolicy};
use tree::static_record_bytes_sm::{StaticRecordBytesPersist, StaticRecordBytesPolicy};
use tree::static_record_call_sm::{StaticRecordCallPersist, StaticRecordCallPolicy};
use tree::static_record_enum_sm::{StaticRecordEnumPersist, StaticRecordEnumPolicy};
use tree::static_record_fields_sm::{StaticRecordFieldsPersist, StaticRecordFieldsPolicy};
use tree::static_record_list_fields_sm::{
    StaticRecordListFieldsPersist, StaticRecordListFieldsPolicy,
};
use tree::static_record_list_index_sm::{
    StaticRecordListIndexPersist, StaticRecordListIndexPolicy,
};
use tree::static_record_list_rows_sm::{StaticRecordListRowsPersist, StaticRecordListRowsPolicy};
use tree::static_record_list_sm::{StaticRecordListPersist, StaticRecordListPolicy};
use tree::static_record_real32_sm::{StaticRecordReal32Persist, StaticRecordReal32Policy};
use tree::static_record_real_sm::{StaticRecordRealPersist, StaticRecordRealPolicy};
use tree::static_record_sm::{StaticRecordPersist, StaticRecordPolicy};
use tree::static_record_string_sm::{StaticRecordStringPersist, StaticRecordStringPolicy};
use tree::static_render_sm::{StaticRenderPersist, StaticRenderPolicy};
use tree::static_schema_revision_sm::{StaticSchemaRevisionPersist, StaticSchemaRevisionPolicy};
use tree::static_send_content_sm::{StaticSendContentPersist, StaticSendContentPolicy};
use tree::static_send_delay_sm::{StaticSendDelayPersist, StaticSendDelayPolicy};
use tree::static_send_event_sm::{StaticSendEventPersist, StaticSendEventPolicy};
use tree::static_send_idlocation_sm::{StaticSendIdlocationPersist, StaticSendIdlocationPolicy};
use tree::static_send_namelist_sm::{StaticSendNamelistPersist, StaticSendNamelistPolicy};
use tree::static_send_params_sm::{StaticSendParamsPersist, StaticSendParamsPolicy};
use tree::static_send_target_sm::{StaticSendTargetPersist, StaticSendTargetPolicy};
use tree::static_send_type_sm::{StaticSendTypePersist, StaticSendTypePolicy};
use tree::static_set_sm::{StaticSetPersist, StaticSetPolicy};
use tree::static_state_algorithm_enum_sm::{
    StaticStateAlgorithmEnumPersist, StaticStateAlgorithmEnumPolicy,
};
use tree::static_state_algorithm_optional_sm::{
    StaticStateAlgorithmOptionalPersist, StaticStateAlgorithmOptionalPolicy,
};
use tree::static_state_algorithm_sm::{StaticStateAlgorithmPersist, StaticStateAlgorithmPolicy};
use tree::static_regexp_sm::{StaticRegexpPersist, StaticRegexpPolicy};
use tree::static_string_capacity_sm::{StaticStringCapacityPersist, StaticStringCapacityPolicy};
use tree::static_string_literal_sm::{StaticStringLiteralPersist, StaticStringLiteralPolicy};
use tree::static_text_record_sm::{StaticTextRecordPersist, StaticTextRecordPolicy};
use tree::static_timers_sm::{StaticTimersPersist, StaticTimersPolicy};
use tree::static_union_sm::{StaticUnionPersist, StaticUnionPolicy};
use tree::static_whole_payload_sm::{StaticWholePayloadPersist, StaticWholePayloadPolicy};
use tree::static_wire_enum_sm::{StaticWireEnumPersist, StaticWireEnumPolicy};
use tree::static_wire_wide_sm::{StaticWireWidePersist, StaticWireWidePolicy};
use tree::static_wrapping_counter_sm::{StaticWrappingCounterPersist, StaticWrappingCounterPolicy};
use tree::sync_client_sm::{SyncClientPersist, SyncClientPolicy};

/// The stack each replay runs on, far past what any machine here needs.
///
/// A machine of `tree` that keeps its collections in itself (`Inline`) is as
/// large as its bounds: the standard shared record list holds lists of up to
/// 1024 records, and lists of up to 512 whose every record holds a text of up
/// to 96 bytes, all in the value (docs/adr/0086, section 16.3). A build
/// without optimisation copies that value through every frame between the test
/// and a step, and copies each list an action hands an algorithm into the
/// frames of the call, which a test thread's stack of 2 MiB does not hold. A
/// host on a microcontroller places such a machine in a `static`; the replay
/// gives it a stack it fits, of which a run uses only what it touches.
const REPLAY_STACK_BYTES: usize = 128 << 20;

/// Runs `test`, the whole of one test, the building of its machine included, on
/// a thread of [`REPLAY_STACK_BYTES`] named as the test's own, and fails as it
/// fails, with its own panic.
fn on_a_stack_the_machine_fits(test: impl FnOnce() + Send + 'static) {
    let name = std::thread::current()
        .name()
        .unwrap_or("replay")
        .to_string();
    let run = std::thread::Builder::new()
        .name(name)
        .stack_size(REPLAY_STACK_BYTES)
        .spawn(test)
        .expect("a thread for the replay");
    if let Err(panic) = run.join() {
        std::panic::resume_unwind(panic);
    }
}

// What one step does and what it is held to is `sce_rust_scenarios::replay`.

#[test]
fn sync_client_runs_its_scenario() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(SyncClientPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/sync_client.json"
            ),
        );
    });
}

// An event arrives by name from outside the document, so the names it can
// arrive under are open: a name the document never writes reaches the
// transition whose descriptor is a token prefix of it.
#[test]
fn static_event_arrival_delivers_a_name_the_document_does_not_write() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticEventArrivalPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_event_arrival.json"
            ),
        );
    });
}

// ...and where the document listens with `event="*"`, a name no descriptor
// it writes extends is delivered as the wildcard event, not dropped.
#[test]
fn static_event_wildcard_takes_a_name_the_document_does_not_write() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticEventWildcardPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_event_wildcard.json"
            ),
        );
    });
}

#[test]
fn static_counter_counts_to_the_flag_and_lets_go() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticCounterPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_counter.json"
            ),
        );
    });
}

// A top-level final's <donedata> params are read from the machine's fields
// when it is entered, and the pair whose value does not fit is left out.
#[test]
fn static_donedata_hands_the_done_event_its_params() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticDonedataPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_donedata.json"
            ),
        );
    });
}

// A byte string crosses a <param> and a <donedata> as its byte-exact Latin-1 text:
// sent to itself and read back through the typed payload, and carried by the done
// event's data.
#[test]
fn static_bytes_wire_carries_a_byte_string_as_its_latin1_text() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticBytesWirePolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_bytes_wire.json"
            ),
        );
    });
}

// A top-level final whose <donedata> names a record in its `<content expr>` hands
// its done event the pairs of the record's fields, read when the state is entered.
#[test]
fn static_donedata_record_is_the_pairs_of_its_fields() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticDonedataRecordPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_donedata_record.json"
            ),
        );
    });
}

// A top-level final whose <donedata> is inline <content> hands its done event the
// text as the string it spells, with no script engine to read it as a number.
#[test]
fn static_donedata_content_is_the_text_it_spells() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticDonedataContentPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_donedata_content.json"
            ),
        );
    });
}

// A top-level final whose <donedata> carries a <content expr> that names one value
// hands its done event that value as its whole data: a number as its digits, a
// string quoted, and one that cannot be computed as the empty string.
#[test]
fn static_donedata_content_value_is_the_whole_data() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticDonedataContentPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_donedata_content_value.json"
            ),
        );
    });
}

#[test]
fn static_donedata_content_text_is_the_whole_data() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticDonedataContentPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_donedata_content_text.json"
            ),
        );
    });
}

#[test]
fn static_donedata_content_that_cannot_be_computed_is_the_empty_string() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticDonedataContentPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_donedata_content_lost.json"
            ),
        );
    });
}

#[test]
fn static_counter_counts_to_its_bound() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticCounterPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_counter_bound.json"
            ),
        );
    });
}

#[test]
fn static_overflow_keeps_its_value_and_says_so() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticOverflowPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_overflow.json"
            ),
        );
    });
}

#[test]
fn static_wrapping_counter_wraps_and_saturates_and_raises_nothing() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticWrappingCounterPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_wrapping_counter.json"
            ),
        );
    });
}

#[test]
fn static_block_ends_at_the_error_that_ends_it() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticBlockEndsPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_block_ends.json"
            ),
        );
    });
}

#[test]
fn static_block_ends_list_ends_at_a_full_list() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticBlockEndsListPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_block_ends_list.json"
            ),
        );
    });
}

#[test]
fn static_list_fills_to_its_capacity_and_is_emptied() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticListPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_list.json"
            ),
        );
    });
}

#[test]
fn static_list_assign_takes_what_an_algorithm_returns_whole() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticListAssignPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_list_assign.json"
            ),
        );
    });
}

#[test]
fn static_list_index_reads_an_element_and_refuses_one_that_is_not_there() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticListIndexPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_list_index.json"
            ),
        );
    });
}

// A list of texts (docs/adr/0086, section 7.3): each element held to the bound
// of its element type, a longer text appended to it refused as a full list's
// append is, read by an index, walked and emptied.
#[test]
fn static_list_text_holds_each_text_to_its_elements_bound() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticListTextPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_list_text.json"
            ),
        );
    });
}

#[test]
fn static_record_steps_no_further_than_the_month_allows() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record.json"
            ),
        );
    });
}

#[test]
fn static_list_call_hands_a_list_to_an_algorithm_to_be_read() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticListCallPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_list_call.json"
            ),
        );
    });
}

#[test]
fn static_record_call_hands_a_record_to_an_algorithm_and_takes_it_back_whole() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordCallPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record_call.json"
            ),
        );
    });
}

#[test]
fn static_record_fields_updates_a_record_a_field_at_a_time() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordFieldsPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record_fields.json"
            ),
        );
    });
}

// A record whose schema holds a list is filled from a typed payload a field at a
// time, the list among them, each written through the record the machine holds.
#[test]
fn static_record_list_fields_fills_a_record_whose_schema_holds_a_list_a_field_at_a_time() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordListFieldsPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record_list_fields.json"
            ),
        );
    });
}

// A record's field takes a list whole from a call of an algorithm and from a list
// variable, and keeps what it held where the call fails (docs/adr/0223, D1 to D3).
#[test]
fn static_whole_field_takes_a_list_whole_into_a_records_field() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticWholeFieldPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_whole_field.json"
            ),
        );
    });
}

// A list whose element is a record that holds a list (docs/adr/0108, D13 item
// 1): each record appended is a copy the list holds, read through an index and
// a loop, and the list is saved as the array of its records.
#[test]
fn static_record_list_rows_holds_a_copy_of_each_record_that_holds_a_list() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordListRowsPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record_list_rows.json"
            ),
        );
    });
}

#[test]
fn static_record_enum_holds_an_enum_in_a_field_of_a_record() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordEnumPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record_enum.json"
            ),
        );
    });
}

#[test]
fn static_record_real32_holds_a_single_field_as_the_single_nearest_the_payload() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordReal32Policy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record_real32.json"
            ),
        );
    });
}

// A record's bytes field is held to the bytes its schema declares, and saved as its
// byte-exact Latin-1 text: an assignment past the bound — from a literal or a bytes
// variable — writes nothing, raises `error.execution` and ends its block, and a
// list of such records holds copies with their bytes.
#[test]
fn static_record_bytes_holds_a_bytes_field_within_the_bound_its_schema_declares() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordBytesPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record_bytes.json"
            ),
        );
    });
}

// The bytes an event's payload carries are read into a bytes variable, into a
// record's field and into a whole record, each held to its own bound, and a payload
// that does not read as its schema is refused whole.
#[test]
fn static_payload_bytes_reads_the_bytes_an_event_carries_within_their_bounds() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticPayloadBytesPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_payload_bytes.json"
            ),
        );
    });
}

// A composed payload is read at depths 1 to 3, and a delivery outside its type at any
// depth is refused whole, before any transition is selected, error.execution raised
// once (docs/adr/0086, sections 4.2, 6 and 14.2).
#[test]
fn static_composed_payload_reads_a_payload_at_any_depth_and_refuses_one_outside_its_type() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticComposedPayloadPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_composed_payload.json"
            ),
        );
    });
}

// A list of a payload that may be absent is measured, indexed and walked where a test
// proves it present, a loop inside a loop over it included: a list of numbers, of
// texts and of records, and one each element of a list holds. An absent list and an
// empty one are two values, and one past its bound is refused whole (docs/adr/0055,
// section 3; docs/adr/0086, section 6).
#[test]
fn static_optional_list_payload_walks_a_list_that_may_be_absent_where_it_is_proven() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticOptionalListPayloadPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_optional_list_payload.json"
            ),
        );
    });
}

// A <content expr> that names a record carries it whole as the event's data, a
// composed field included: a payload relayed by `_event.data` comes back as it was
// sent, and a record variable that holds a list is read back field by field
// (docs/adr/0086, section 5.2, as amended 2026-12-03).
#[test]
fn static_composed_content_carries_a_record_whole_as_the_events_data() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticComposedContentPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_composed_content.json"
            ),
        );
    });
}

// A payload whose records and enum the statechart does not import is relayed whole
// by `_event.data`: they are known through the imports of the schema that holds
// them, and what comes back is what was sent (docs/adr/0086, section 1.8, as
// amended 2026-12-03).
#[test]
fn static_composed_relay_relays_a_record_a_schema_imports_without_an_import_of_its_own() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticComposedRelayPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_composed_relay.json"
            ),
        );
    });
}

#[test]
fn static_record_string_holds_a_string_field_within_the_bound_its_schema_declares() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordStringPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record_string.json"
            ),
        );
    });
}

// A text template rendered into a string variable (docs/adr/0087, section 3.1):
// the same bytes on every lane, an untrusted text fenced with every marker
// removed, and a hole that fails writing nothing.
#[test]
fn static_render_puts_each_hole_into_the_variable_that_holds_the_text() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRenderPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_render.json"
            ),
        );
    });
}

#[test]
fn static_record_real_holds_a_real_field_to_the_bit() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordRealPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record_real.json"
            ),
        );
    });
}

// A 64-bit integer crosses a `<send>`'s `<param>` as the text of its digits and is
// read back from it: the low digits of a value past 2^53 are the ones that were
// sent, and a number past 2^53 - 1 is refused where it is read.
#[test]
fn static_wire_wide_carries_a_64_bit_integer_as_its_digits() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticWireWidePolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_wire_wide.json"
            ),
        );
    });
}

// A text read into a record of a schema, or its refusal kept as a record of the
// standard refusal document, the same code, pointer and bound on every lane
// (docs/adr/0087, section 9.1).
// A value written as the JSON text of its schema, or why not kept as a record of
// the standard refusal document: a total print with no refusal, one past its
// place that leaves the place as it was, and one that fits its place exactly
// (docs/adr/0185, D2 and D4). Rust is the one lane whose runtime holds the
// printer (D8).
#[test]
fn static_print_writes_a_value_as_its_json_text_or_keeps_its_refusal() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticPrintPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_print.json"
            ),
        );
    });
}

#[test]
fn static_lift_reads_a_text_into_a_record_or_keeps_its_refusal() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticLiftPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_lift.json"
            ),
        );
    });
}

// The text of a version read into a record by the grammar of a text codec, or
// why not kept as a record of the standard refusal document with the offset of
// the byte refused: each code the reader of a version can answer, at the place
// being read (docs/adr/0163, D6 and D12). Rust is the one lane whose runtime
// holds the reader of a text by a plan.
#[test]
fn static_lift_version_reads_a_text_by_its_grammar_or_keeps_its_refusal() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticLiftVersionPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_lift_version.json"
            ),
        );
    });
}

// A text read into a record that holds a list of records, or its refusal kept, at
// every depth of the record: the list's counts, a field of an item, and a container
// opened past the deepest the record holds (docs/adr/0087, "Landing order" item 8).
// A map of amounts by a number: a put of an absent key goes last and of a held
// one replaces its value where it stands; `has`, a read that fails for an
// absent key, a remove with and without an outcome, and `<sce:clear>`
// (docs/adr/0108, D2 to D4).
#[test]
fn static_map_puts_reads_and_removes_by_key() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map.json"
            ),
        );
    });
}

// A full map answers `full` as a value where the put names an outcome, and
// fails where it names none (docs/adr/0108, D4).
#[test]
fn static_map_full_answers_full_and_fails_without_an_outcome() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapFullPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_full.json"
            ),
        );
    });
}

// A map of records: a field read at a key, and the value taken whole into a
// record variable as a copy (docs/adr/0108, D2 and D3).
#[test]
fn static_map_record_reads_a_field_and_copies_a_value() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapRecordPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_record.json"
            ),
        );
    });
}

// A map keyed by a record of two 64-bit halves, compared field by field, and
// looked up by the payload taken whole (docs/adr/0108, D1 and D3).
#[test]
fn static_map_composite_key_keeps_swapped_halves_apart() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapCompositeKeyPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_composite_key.json"
            ),
        );
    });
}

// The order of a map's entries is the order their keys were first put, and a
// walk that removes each key it meets walks a copy (docs/adr/0108, D2, D5 and
// D6).
#[test]
fn static_map_order_walks_the_entries_in_the_order_they_were_put() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapOrderPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_order.json"
            ),
        );
    });
}

// A map and a set walked in the order of the comparison their types name, the
// highest id first and the lowest protocol first: a put of an absent key takes
// its place by the comparison, a key put again keeps its place, a key removed
// and put again takes its place by key, and a full map is as it was
// (docs/adr/0207, D1, D4 and D5).
#[test]
fn static_map_key_order_walks_the_entries_in_the_order_their_types_name() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapKeyOrderPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_key_order.json"
            ),
        );
    });
}

// Maps walked in the order of a comparison, lent to the algorithms that take
// them: one puts into the map it is lent in place, where the lender's
// comparison places the key, one returns a map of another order, built in the
// adapter's destination and taken whole, and one walks a set of its own in the
// order its own import names (docs/adr/0207, D4 and D6).
#[test]
fn static_map_key_order_lent_lends_its_maps_in_the_order_their_types_name() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapKeyOrderLentPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_key_order_lent.json"
            ),
        );
    });
}

// A table lent to an algorithm that writes each peer's latest generation into
// it in place and answers a union, taken by `<sce:call location>`, through a
// full table (docs/adr/0108, D6 items 2 and 4).
#[test]
fn static_map_take_lends_its_table_to_an_algorithm_that_writes_it_in_place() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapTakePolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_take.json"
            ),
        );
    });
}

// A list of texts the machine keeps lent to an algorithm with a map, and the list
// it returns taken whole into a record's field, a map variable into another
// (docs/adr/0223, D1, D2 and D6).
#[test]
fn static_code_bits_takes_what_an_algorithm_returns_whole_into_a_records_field() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticCodeBitsPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_code_bits.json"
            ),
        );
    });
}

// A map an algorithm returns, built in the adapter's destination of the
// return's bound and taken whole into a map variable of a larger bound, which
// keeps what it held where the call fails (docs/adr/0108, D5).
#[test]
fn static_map_returned_takes_the_map_an_algorithm_returns_whole() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapReturnedPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_returned.json"
            ),
        );
    });
}

// The table a router keeps by key expression and by peer (docs/adr/0108, D12):
// a map whose value is a map, the inner map taken out, written and put back
// whole, and the key expressions a purge empties kept in a list of texts
// (docs/adr/0086, section 7.3) and removed after the walk.
#[test]
fn linkstate_interest_keeps_each_peer_under_each_key_expression() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(LinkstateInterestPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/linkstate_interest.json"
            ),
        );
    });
}

// A map whose value is a map (docs/adr/0108, D12): the empty inner map put at a
// key with no value, written in place through `slots[1]`, its own outcome when
// it is full, read and walked through the place; a key that is absent fails the
// write and creates nothing.
#[test]
fn static_map_nested_writes_a_map_held_at_a_key_in_place() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapNestedPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_nested.json"
            ),
        );
    });
}

// A map whose value is a list (docs/adr/0108, D12): the empty list put at a key,
// appended to through `samples[1]` until it is full, walked and emptied where it
// stands; an append through a key that is absent creates nothing.
#[test]
fn static_map_list_appends_to_a_list_held_at_a_key() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapListPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_list.json"
            ),
        );
    });
}

// A map whose value is a record that holds a list (docs/adr/0108, D12 rule 9):
// the record variable put at a key is a copy, its list appended to through
// `rows[1].tags`, read, walked and emptied where it stands.
#[test]
fn static_map_record_list_appends_to_the_list_a_held_record_holds() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapRecordListPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_record_list.json"
            ),
        );
    });
}

// A map whose value is a record that holds a map (docs/adr/0108, D13 item 2):
// the record variable put at a key is a copy, its map written through
// `hats[1].subs`, its own outcome when it is full, read, walked and emptied
// where it stands, and saved as the array of its entries inside the record.
#[test]
fn static_map_record_map_writes_the_map_a_held_record_holds() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticMapRecordMapPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_map_record_map.json"
            ),
        );
    });
}

// A set of texts: a held key is `replaced` and stays where it was, one past the
// bound is `full`, and a walk meets the keys in order (docs/adr/0108, D1 to D5).
#[test]
fn static_set_holds_its_keys_in_the_order_they_were_put() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticSetPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_set.json"
            ),
        );
    });
}

#[test]
fn static_lift_list_reads_a_text_into_a_record_that_holds_a_list() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticLiftListPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_lift_list.json"
            ),
        );
    });
}

// A JSON object of a shape no schema declares: the three cases of a member, two
// values compared and not two spellings, each bound met and passed on a delivery
// and on a lift, a copy out of a record and into one of larger bounds, a send, a
// saved state and a `<donedata>` (docs/adr/0163, "Amendment (2026-12-25)", A8).
#[test]
fn static_json_object_holds_the_value_and_not_its_spelling() {
    on_a_stack_the_machine_fits(|| {
        replay_with_hosts(
            Box::new(Engine::new(StaticJsonObjectPolicy::new())),
            |engine| engine.save().expect("saves"),
            Hosts::none().restorer(|saved| {
                Box::new(
                    Engine::<StaticJsonObjectPolicy>::restore_with(
                        StaticJsonObjectPolicy::new(),
                        saved,
                        SceClock::default(),
                        0,
                    )
                    .expect("the saved machine restores"),
                )
            }),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_json_object.json"
            ),
        );
    });
}

// ... and one in two cases of one union, under one name and two depths, which the
// tag tells apart wherever the text writes it.
#[test]
fn static_json_object_union_holds_the_value_in_the_case_its_tag_names() {
    on_a_stack_the_machine_fits(|| {
        replay_with_hosts(
            Box::new(Engine::new(StaticJsonObjectUnionPolicy::new())),
            |engine| engine.save().expect("saves"),
            Hosts::none().restorer(|saved| {
                Box::new(
                    Engine::<StaticJsonObjectUnionPolicy>::restore_with(
                        StaticJsonObjectUnionPolicy::new(),
                        saved,
                        SceClock::default(),
                        0,
                    )
                    .expect("the saved machine restores"),
                )
            }),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_json_object_union.json"
            ),
        );
    });
}

// A payload that holds a union, read by testing its tag; a union variable built
// at a case, written by a proven field and taken whole; a text lifted into a
// union or its refusal kept; and every union read back from a saved state by
// its tag (docs/adr/0092, sections 4 and 6.1).
#[test]
fn static_union_reads_writes_lifts_and_restores_a_union_by_its_tag() {
    on_a_stack_the_machine_fits(|| {
        replay_with_hosts(
            Box::new(Engine::new(StaticUnionPolicy::new())),
            |engine| engine.save().expect("saves"),
            Hosts::none().restorer(|saved| {
                Box::new(
                    Engine::<StaticUnionPolicy>::restore_with(
                        StaticUnionPolicy::new(),
                        saved,
                        SceClock::default(),
                        0,
                    )
                    .expect("the saved machine restores"),
                )
            }),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_union.json"
            ),
        );
    });
}

// A machine built from the values its deployment supplies (docs/adr/0109, D12): the
// scenario's `deployment`, read by the reader the machine's build wrote as a host reads
// a configuration file, builds the machine and the one a restore builds, and the saved
// state the restore reads holds none of the values.
#[test]
fn static_deployment_is_built_from_the_values_its_deployment_supplies() {
    on_a_stack_the_machine_fits(|| {
        let text = include_str!(
            "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_deployment.json"
        );
        let deployment = sce_rust_scenarios::deployment_of(text, StaticDeploymentDeployment::read);
        replay_with_hosts(
            Box::new(Engine::new(StaticDeploymentPolicy::new(deployment.clone()))),
            |engine| engine.save().expect("saves"),
            Hosts::none().restorer(|saved| {
                Box::new(
                    Engine::<StaticDeploymentPolicy>::restore_with(
                        StaticDeploymentPolicy::new(deployment.clone()),
                        saved,
                        SceClock::default(),
                        0,
                    )
                    .expect("the saved machine restores"),
                )
            }),
            text,
        );
    });
}

// A machine built from a table its deployment supplies (docs/adr/0109, D12), a list
// of records under a named bound, replayed from `text`: the scenario's `deployment`,
// read by the reader the machine's build wrote, builds the machine and the one a
// restore builds, since the saved state holds no row of the table.
fn replay_static_deployed_table(text: &str) {
    let deployment = sce_rust_scenarios::deployment_of(text, StaticDeployedTableDeployment::read);
    replay_with_hosts(
        Box::new(Engine::new(StaticDeployedTablePolicy::new(
            deployment.clone(),
        ))),
        |engine| engine.save().expect("saves"),
        Hosts::none().restorer(|saved| {
            Box::new(
                Engine::<StaticDeployedTablePolicy>::restore_with(
                    StaticDeployedTablePolicy::new(deployment.clone()),
                    saved,
                    SceClock::default(),
                    0,
                )
                .expect("the saved machine restores"),
            )
        }),
        text,
    );
}

// The table is read a row at a time by an index: a field of the row under a cursor in
// an assignment, an operand and a guard, the row whole into a record of its schema,
// and every row as the item of a loop and by the loop's index. An index that is not
// below the table's length reads nothing, leaves what the statement would have
// written as it was and raises `error.execution`.
#[test]
fn static_deployed_table_reads_its_rows_by_an_index() {
    on_a_stack_the_machine_fits(|| {
        replay_static_deployed_table(include_str!(
            "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_deployed_table.json"
        ));
    });
}

// A table of no rows is a list within its bound: the machine starts, every read by
// an index fails, the index computed from the length among them, and a walk of the
// table runs its body no times.
#[test]
fn static_deployed_table_reads_no_row_of_an_empty_table() {
    on_a_stack_the_machine_fits(|| {
        replay_static_deployed_table(include_str!(
            "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_deployed_table_empty.json"
        ));
    });
}

// A machine opened with values its opener gives (docs/adr/0206, D3 and D4),
// replayed from `text`: the scenario's `open`, read by the reader the machine's
// build wrote, opens the machine and the one a restore opens, each over runs made
// for the replay's life at the lengths the values need, since the saved state holds
// the maps' entries and neither value.
fn replay_static_open_frames(text: &str) {
    const SESSION: sce_rust_runtime::helpers::session_id::SessionId =
        sce_rust_runtime::helpers::session_id::SessionId::new("replay");
    let opened = sce_rust_scenarios::open_of(text, StaticOpenFramesOpen::read);
    let open = || {
        let lent = opened
            .needs()
            .expect("the scenario's `open` is in the range its machine declares")
            .for_life();
        StaticOpenFramesPolicy::open(SESSION, opened, lent)
            .expect("the machine opens over runs of the lengths its values need")
    };
    replay_with_hosts(
        Box::new(Engine::new(open())),
        |engine| engine.save().expect("saves"),
        Hosts::none().restorer(|saved| {
            Box::new(
                Engine::<StaticOpenFramesPolicy<'static>>::restore_with(
                    open(),
                    saved,
                    SceClock::default(),
                    0,
                )
                .expect("the saved machine restores"),
            )
        }),
        text,
    );
}

// Each map keeps its values in stripes of `room` bytes and holds at most `sensors`
// entries: a put past either writes nothing and raises `error.execution`, a key is
// asked, read and walked as a map's is, and a restore opens the machine with its own
// values and takes the entries back.
#[test]
fn static_open_frames_holds_its_maps_over_the_runs_its_opener_lends() {
    on_a_stack_the_machine_fits(|| {
        replay_static_open_frames(include_str!(
            "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_open_frames.json"
        ));
    });
}

// The same machine opened with other values holds other widths and other counts:
// what a map holds is bounded by its open, not by the build.
#[test]
fn static_open_frames_is_bounded_by_the_values_it_is_opened_with() {
    on_a_stack_the_machine_fits(|| {
        replay_static_open_frames(include_str!(
            "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_open_frames_wide.json"
        ));
    });
}

// An open is refused by name, and no machine is opened (docs/adr/0206, D3): a value
// outside the range its declaration admits before any run is asked for, and a run
// lent shorter than the values need, named as the machine's `Lent` names it.
#[test]
fn static_open_frames_refuses_a_value_out_of_range_and_a_run_lent_short() {
    on_a_stack_the_machine_fits(|| {
        use sce_rust_runtime::OpenRefused;
        const SESSION: sce_rust_runtime::helpers::session_id::SessionId =
            sce_rust_runtime::helpers::session_id::SessionId::new("replay");
        let narrow = StaticOpenFramesOpen {
            room: 3,
            sensors: 2,
        };
        assert_eq!(
            narrow.needs(),
            Err(OpenRefused::OutOfRange {
                value: "room",
                given: 3,
                least: 4,
                most: 64,
            })
        );
        let one = StaticOpenFramesOpen {
            room: 4,
            sensors: 1,
        };
        let two = StaticOpenFramesOpen {
            room: 4,
            sensors: 2,
        };
        let short = one.needs().expect("one sensor is in range").for_life();
        let refused = StaticOpenFramesPolicy::open(SESSION, two, short).err();
        assert_eq!(
            refused,
            Some(OpenRefused::Short {
                run: "frames_slots",
                needs: 2,
                lent: 1,
            }),
            "the runs lent for one sensor are short for two"
        );
    });
}

// The payload of an event is a record of its schema taken whole: it replaces a
// record variable in one assignment and is appended whole to a list.
#[test]
fn static_whole_payload_is_taken_whole_as_a_record() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticWholePayloadPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_whole_payload.json"
            ),
        );
    });
}

// A delivery written against an earlier revision of a schema that grew lacks the
// fields a later revision added, and takes their defaults; a delivery that lacks a
// field of the first revision is refused, and a field the schema does not name is
// not read.
#[test]
fn static_schema_revision_takes_the_defaults_of_the_fields_added_since() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticSchemaRevisionPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_schema_revision.json"
            ),
        );
    });
}

#[test]
fn static_record_list_index_reads_a_field_of_the_element_it_indexes() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordListIndexPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record_list_index.json"
            ),
        );
    });
}

#[test]
fn static_record_list_appends_a_record_whole_and_walks_it_by_field() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRecordListPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_record_list.json"
            ),
        );
    });
}

// A native host action takes the machine's variables as typed arguments, each
// read when the call is made, and the generated recording host is what the
// scenario's `host_calls` are read from: one call per entry of `idle`, with the
// datamodel as it stood.
//
// The machine is the replay crate's own copy of the committed one, not this
// crate's: the function that turns what its host recorded into scenario calls
// is written over that copy's types, and the two are different types though
// they are one file.
#[test]
fn static_host_call_tells_its_host_what_the_datamodel_held() {
    on_a_stack_the_machine_fits(|| {
        use scenarios_tree::static_host_call_sm::{
            RecordingStaticHostCallActions, StaticHostCallPersist, StaticHostCallPolicy,
        };
        let mut seen = 0usize;
        replay_with_host(
            Engine::new(StaticHostCallPolicy::new(
                RecordingStaticHostCallActions::default(),
            )),
            |engine| engine.save().expect("saves"),
            |engine| hosts::static_host_call(engine, &mut seen),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_host_call.json"
            ),
        );
    });
}

// A machine that states a duty (docs/adr/0038): `engaged` takes the duty
// `start_keepalive` on entry and gives it back, through `released-by`, on its
// `<onexit>`, beside the notice `note_engaged`. The recording host performs
// nothing and so only simulates, which a machine with a duty refuses unless it is
// built for one: this replay builds it through `new_simulated`, and the scenario
// holds what the host was told, in order.
#[test]
fn static_host_duty_gives_its_host_the_duty_and_its_release() {
    on_a_stack_the_machine_fits(|| {
        use scenarios_tree::static_host_duty_sm::{
            RecordingStaticHostDutyActions, StaticHostDutyPersist, StaticHostDutyPolicy,
        };
        let mut seen = 0usize;
        replay_with_host(
            Engine::new(StaticHostDutyPolicy::new_simulated(
                RecordingStaticHostDutyActions::default(),
            )),
            |engine| engine.save().expect("saves"),
            |engine| hosts::static_host_duty(engine, &mut seen),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_host_duty.json"
            ),
        );
    });
}

// A machine built from the values its deployment supplies (docs/adr/0109, D12) that
// lends a byte string to an algorithm in a guard and in an assignment and to a duty
// its host takes (docs/adr/0038), and paces itself with delayed sends to its own
// internal queue. The recording host only simulates, so the machine is built
// through `new_simulated`, on a manual clock the scenario's `advance_ms` steps move.
#[test]
fn static_deployed_frames_lends_its_frame_and_paces_itself_by_its_deployment() {
    on_a_stack_the_machine_fits(|| {
        use scenarios_tree::static_deployed_frames_sm::{
            RecordingStaticDeployedFramesActions, StaticDeployedFramesDeployment,
            StaticDeployedFramesPersist, StaticDeployedFramesPolicy,
        };
        let text = include_str!(
            "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_deployed_frames.json"
        );
        let deployment =
            sce_rust_scenarios::deployment_of(text, StaticDeployedFramesDeployment::read);
        let mut engine = Engine::new(StaticDeployedFramesPolicy::new_simulated(
            RecordingStaticDeployedFramesActions::default(),
            deployment,
        ));
        engine.set_clock(SceClock::Manual(0));
        let mut seen = 0usize;
        replay_with_host(
            engine,
            |engine| engine.save().expect("saves"),
            |engine| hosts::static_deployed_frames(engine, &mut seen),
            text,
        );
    });
}

// A lease re-armed lazily (docs/adr/0172, D1 to D4): the host writes the instant its
// peer was last heard into its own row, `heard_ms`, which the machine reads as each
// turn opens, and the lease's event reads it and the turn's instant, `_x.now_ms`, and
// either re-arms for the time left or expires. The scenario moves the clock in coarse
// steps and the lease expires one lease after the last receipt exactly, held to the
// same answer as the Interpreter, which replays the same file. The machine is the
// replay crate's own copy, whose recording host the scenario gives the input through
// a shared borrow, as a host writes its row.
#[test]
fn static_lease_expires_one_lease_after_its_peer_was_last_heard() {
    on_a_stack_the_machine_fits(|| {
        use scenarios_tree::static_lease_sm::{
            RecordingStaticLeaseActions, StaticLeasePersist, StaticLeasePolicy,
        };
        let mut engine = Engine::new(StaticLeasePolicy::new(
            RecordingStaticLeaseActions::default(),
        ));
        engine.set_clock(SceClock::Manual(0));
        let mut seen = 0usize;
        replay_with_hosts(
            Box::new(engine),
            |engine| engine.save().expect("saves"),
            Hosts::none()
                .host_calls(|engine| hosts::static_lease(engine, &mut seen))
                .inputs(hosts::static_lease_input),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_lease.json"
            ),
        );
    });
}

// A child that declares `<sce:action>`s is built with the host its parent's host
// answers for it, and what the child asked of it is what the scenario's
// `child_hosts` holds. The parent's recording host takes the function that answers
// each child's host, and `hosts::static_child_host` writes what each child asked
// into the book the replay reads. The machine is the replay crate's own copy, as
// `static_host_call`'s is.
#[test]
fn static_child_host_gives_each_start_of_its_child_a_host_of_its_own() {
    on_a_stack_the_machine_fits(|| {
        use scenarios_tree::static_child_host_sm::{StaticChildHostPersist, StaticChildHostPolicy};
        let book = hosts::ChildHosts::default();
        replay_with_hosts(
            Box::new(Engine::new(StaticChildHostPolicy::new(
                hosts::static_child_host(&book),
            ))),
            |engine| engine.save().expect("saves"),
            Hosts::none().child_hosts(|| book.take()),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_child_host.json"
            ),
        );
    });
}

// A hybrid `<invoke>` is given the host answered for the candidate it starts and for
// no other.
#[test]
fn static_child_host_hybrid_gives_a_candidate_the_host_answered_for_it() {
    on_a_stack_the_machine_fits(|| {
        use scenarios_tree::static_child_host_hybrid_sm::{
            StaticChildHostHybridPersist, StaticChildHostHybridPolicy,
        };
        let book = hosts::ChildHosts::default();
        replay_with_hosts(
            Box::new(Engine::new(StaticChildHostHybridPolicy::new(
                hosts::static_child_host_hybrid(&book),
            ))),
            |engine| engine.save().expect("saves"),
            Hosts::none().child_hosts(|| book.take()),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_child_host_hybrid.json"
            ),
        );
    });
}

// A child session that talks to a Mesh peer is given a router of its own by the
// factory the replay registers as the machine's host (SCE_MESH.md, Child Sessions
// in Mesh): what it sends is recorded under its invoke and start, and a step's
// `invoke` reaches it through that router, a grandchild's through the router its
// parent's router answered for it.
#[test]
fn static_child_mesh_gives_each_child_a_router_of_its_own() {
    on_a_stack_the_machine_fits(|| {
        use scenarios_tree::static_child_mesh_sm::{StaticChildMeshPersist, StaticChildMeshPolicy};
        replay(
            Engine::new(StaticChildMeshPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_child_mesh.json"
            ),
        );
    });
}

// A child session an <invoke> started is driven through its parent by
// autoforward, takes the events it waits for in order, and its end reaches the
// parent as `done.invoke`, which the parent counts.
#[test]
fn static_invoke_counts_the_run_of_the_child_it_drives() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticInvokePolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_invoke.json"
            ),
        );
    });
}

// An <invoke> hands its child the values its <param>s and `namelist` name, as
// they stand when the invoke executes, after the entry actions, and once.
#[test]
fn static_invoke_params_hands_the_child_its_values_once() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticInvokeParamsPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_invoke_params.json"
            ),
        );
    });
}

// A string an <invoke> hands its child is held to the bound the child declared,
// in bytes: a value past it is left out and raises `error.execution`, and the
// child still starts.
#[test]
fn static_invoke_string_holds_a_handed_string_to_the_childs_bound() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticInvokeStringPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_invoke_string.json"
            ),
        );
    });
}

// A child's variable of `optional<T>` is handed the whole optional value its
// <param> computes (docs/adr/0055, step 10): a value of `T` present, `null` and an
// absent variable absent, and one past the bound the child declared left out.
#[test]
fn static_invoke_optional_hands_a_child_an_optional_value() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticInvokeOptionalPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_invoke_optional.json"
            ),
        );
    });
}

// A tree of sessions saved and restored between steps (docs/adr/0045): the
// restored tree carries on where the saved one stood, the child resumed and not
// started again, so every step holds what a run without the restores holds.
#[test]
fn static_invoke_tree_carries_on_across_a_restore() {
    on_a_stack_the_machine_fits(|| {
        let mut engine = Engine::new(StaticInvokeTreePolicy::new());
        engine.set_clock(SceClock::Manual(0));
        replay_with_hosts(
            Box::new(engine),
            |engine| engine.save_at(0).expect("saves"),
            Hosts::none().restorer(|saved| {
                Box::new(
                    Engine::<StaticInvokeTreePolicy>::restore_with(
                        StaticInvokeTreePolicy::new(),
                        saved,
                        SceClock::Manual(0),
                        0,
                    )
                    .expect("the saved tree restores"),
                )
            }),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_invoke_tree.json"
            ),
        );
    });
}

// One document started four times at once by `src`, each start handed its
// camera's number: the machine tells the four apart by the id it sends to, the
// number each sends back and the id each ends under, and lets one recover at a
// time. A channel handed N ends at its (N+1)th fault, which only a child that
// holds its own number and its own count does.
#[test]
fn static_invoke_channels_tells_four_children_of_one_document_apart() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticInvokeChannelsPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_invoke_channels.json"
            ),
        );
    });
}

// The same story with the tree saved and restored between steps (docs/adr/0045):
// each of the four sessions is resumed under its own invoke id where it stood,
// with the number it was handed and the faults it took.
#[test]
fn static_invoke_channels_resumes_each_child_of_one_document_where_it_stood() {
    on_a_stack_the_machine_fits(|| {
        replay_with_hosts(
            Box::new(Engine::new(StaticInvokeChannelsPolicy::new())),
            |engine| engine.save_at(0).expect("saves"),
            Hosts::none().restorer(|saved| {
                Box::new(
                    Engine::<StaticInvokeChannelsPolicy>::restore_with(
                        StaticInvokeChannelsPolicy::new(),
                        saved,
                        SceClock::default(),
                        0,
                    )
                    .expect("the saved tree restores"),
                )
            }),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_invoke_channels_restored.json"
            ),
        );
    });
}

// A statechart that invokes the standard shared record list by its library name is
// told, after each change the list takes in, what the register it moved holds: its
// count and its values in the order of their dots, a count of 0 when every value was
// written over, and nothing for a write the list already held.
#[test]
fn record_list_parent_is_told_what_each_register_holds() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(RecordListParentPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/record_list_parent.json"
            ),
        );
    });
}

// Two changes that clear one value at once, given in both orders, leave the value gone
// on the list a statechart invoked, with nothing held, and its parent is told each
// register a change moved once (docs/adr/0085, section 9.3).
#[test]
fn record_list_takes_two_concurrent_clears_in_either_order() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(RecordListParentPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/record_list_concurrent_clears.json"
            ),
        );
    });
}

// A statechart that invokes a list that keeps a journal is told each change's verdict:
// its registers once it is accepted or held, `peerRefused` once when it is refused, and
// a provisional change as pending, then confirmed or withdrawn (docs/adr/0093,
// section 3.3).
#[test]
fn record_list_parent_is_told_each_verdict() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(RecordListParentPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/record_list_verdict.json"
            ),
        );
    });
}

// Leaving the state that holds an <invoke> cancels the child, which then ends
// nothing and counts nothing.
#[test]
fn static_invoke_abort_cancels_the_child_with_the_state_that_holds_it() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticInvokePolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_invoke_abort.json"
            ),
        );
    });
}

// A <history> remembers what its parent held when it was left, and entering it
// brings that back: the shallow one the child that was active, the deep one the
// atomic states below, and a deep one of a <parallel> both regions at once. The
// scenario states the whole active configuration of each step.
#[test]
fn static_history_brings_back_what_its_parent_held() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticHistoryPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_history.json"
            ),
        );
    });
}

#[test]
fn static_foreach_walks_a_list_and_a_failing_body_ends_the_block() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticForeachPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_foreach.json"
            ),
        );
    });
}

// docs/adr/0048: a condition, a transform, two lookups, an interpolation and a
// validator called as `Alias(args)`; a lookup whose miss is an error fails into
// error.execution.
#[test]
fn static_forge_calls_calls_the_kinds_that_are_functions() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticForgeCallsPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_forge_calls.json"
            ),
        );
    });
}

#[test]
fn static_real_is_a_native_binary64_field() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRealPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_real.json"
            ),
        );
    });
}

#[test]
fn static_real32_is_a_native_binary32_field() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticReal32Policy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_real32.json"
            ),
        );
    });
}

#[test]
fn static_enum_holds_a_layout_and_the_one_it_came_from() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticEnumPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_enum.json"
            ),
        );
    });
}

// docs/adr/0047: a value of an enum read as the number its variant declares and a
// number read back as the variant that declares it; a number no variant declares
// is error.execution.
#[test]
fn static_enum_number_reads_an_enum_as_its_number_and_back() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticEnumNumberPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_enum_number.json"
            ),
        );
    });
}

// The `eventexpr` of a <send> is a string computed from the machine's fields when
// the send runs, and names the event the send delivers.
#[test]
fn static_send_event_is_named_when_the_send_runs() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticSendEventPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_send_event.json"
            ),
        );
    });
}

// The `targetexpr` of a <send> is a string computed from the machine's fields when
// the send runs, held to the routes the document declares as `sce:targets`
// (docs/adr/0005, decision 3): the send goes by the entry that matches, and a value
// in none of them is error.communication with nothing sent.
#[test]
fn static_send_target_is_chosen_among_the_declared_routes() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticSendTargetPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_send_target.json"
            ),
        );
    });
}

// The `typeexpr` of a <send> is a string computed from the machine's fields when
// the send runs, held to the processors the document declares as `sce:types`
// (docs/adr/0005, decision 3): the send is delivered by the processor the matching
// entry names, and a value in none of them is error.execution with nothing sent.
#[test]
fn static_send_type_is_chosen_among_the_declared_processors() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticSendTypePolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_send_type.json"
            ),
        );
    });
}

// Four delayed sends armed on entering a state are delivered when each is due,
// two due the same moment in the order they were sent, and the last takes the
// machine to its final state; the engine runs on a manual clock, which the
// scenario's `advance_ms` steps move on.
#[test]
fn static_timers_deliver_each_send_when_it_is_due() {
    on_a_stack_the_machine_fits(|| {
        let mut engine = Engine::new(StaticTimersPolicy::new());
        engine.set_clock(SceClock::Manual(0));
        replay(
            engine,
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_timers.json"
            ),
        );
    });
}

// The same machine stopped: a <cancel> by the id of the longest send removes that
// one and no other, so the machine never ends.
#[test]
fn static_timers_stop_cancels_the_send_its_id_names_and_no_other() {
    on_a_stack_the_machine_fits(|| {
        let mut engine = Engine::new(StaticTimersPolicy::new());
        engine.set_clock(SceClock::Manual(0));
        replay(
            engine,
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_timers_stop.json"
            ),
        );
    });
}

// The `delayexpr` of a <send> is a string computed from the machine's fields
// when the send runs, and read as the CSS2 time it must be; the engine runs on a
// manual clock, which the scenario's `advance_ms` and `advance_us` steps move on.
#[test]
fn static_send_delay_is_computed_when_the_send_runs() {
    on_a_stack_the_machine_fits(|| {
        let mut engine = Engine::new(StaticSendDelayPolicy::new());
        engine.set_clock(SceClock::Manual(0));
        replay(
            engine,
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_send_delay.json"
            ),
        );
    });
}

// The `sendidexpr` of a <cancel> is a string computed when the cancel runs, the
// id of the delayed send it removes. The machine's clock is a manual one, which
// the scenario's `advance_ms` steps move on.
#[test]
fn static_cancel_expr_removes_the_send_its_id_names() {
    on_a_stack_the_machine_fits(|| {
        let mut engine = Engine::new(StaticCancelExprPolicy::new());
        engine.set_clock(SceClock::Manual(0));
        replay(
            engine,
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_cancel_expr.json"
            ),
        );
    });
}

// The `idlocation` of a <send> names a string variable the machine writes the
// id it generates for the send to, which a later <cancel sendidexpr> names. The
// machine's clock is a manual one, which the scenario's `advance_ms` steps move
// on.
#[test]
fn static_send_idlocation_hands_the_document_an_id_a_cancel_can_name() {
    on_a_stack_the_machine_fits(|| {
        let mut engine = Engine::new(StaticSendIdlocationPolicy::new());
        engine.set_clock(SceClock::Manual(0));
        replay(
            engine,
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_send_idlocation.json"
            ),
        );
    });
}

// The `<content expr>` of a <send> names a record, which crosses as the pairs
// of its fields: a record variable and the payload of the event the transition
// is on, taken whole.
#[test]
fn static_send_content_carries_the_record_it_names() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticSendContentPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_send_content.json"
            ),
        );
    });
}

// The `namelist` of a <send> names variables the machine holds, each carried as
// the pair `<param name="x" expr="x"/>` it abbreviates, an enum value among
// them as the name its enum declares.
#[test]
fn static_send_namelist_carries_the_variables_it_names() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticSendNamelistPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_send_namelist.json"
            ),
        );
    });
}

// A <send> hands its event the pairs of its <param>s, read from the machine's
// fields when it runs; the pair whose value does not fit is left out, the
// message still goes, and the receiver refuses it for the field it finds
// missing.
#[test]
fn static_send_params_cross_as_the_typed_values_of_the_machine() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticSendParamsPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_send_params.json"
            ),
        );
    });
}

// A statechart hands the algorithms the records and lists it holds, and the
// event's own payload, and takes back what they return: a list or a record
// whole, written only when the call succeeded.
#[test]
fn static_state_algorithm_hands_state_to_an_algorithm_and_takes_it_back() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticStateAlgorithmPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_state_algorithm.json"
            ),
        );
    });
}

// A statechart hands the standard text algorithms the record and the list of
// records it holds, whose text is bounded, and takes back what they return: a
// text past the bound is refused where the payload is taken, the state as it was.
#[test]
fn static_text_record_hands_bounded_text_to_an_algorithm_and_takes_it_back() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticTextRecordPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_text_record.json"
            ),
        );
    });
}

// A statechart hands the algorithms records whose field is a value of an enum, and
// a value of the enum itself, and takes back a list of those records and a value of
// the enum: each crosses by the name its variant is declared with.
#[test]
fn static_state_algorithm_enum_hands_an_enum_to_an_algorithm_and_takes_it_back() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticStateAlgorithmEnumPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_state_algorithm_enum.json"
            ),
        );
    });
}

// A string variable is held to the UTF-8 bytes it declares, not its
// characters: an assignment past the bound writes nothing, raises
// `error.execution` and ends its block.
#[test]
fn static_string_capacity_holds_a_string_to_its_bytes() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticStringCapacityPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_string_capacity.json"
            ),
        );
    });
}

// A regular expression supplied at run time (docs/adr/0149, D3) is a text the
// runtime checked where an event's field was read and where `regexp(t)` made it:
// a text that is none fails the assignment, which leaves the rule as it was.
#[test]
fn static_regexp_is_checked_where_it_is_made() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticRegexpPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_regexp.json"
            ),
        );
    });
}

// A string literal holds the text its escapes denote, whatever quote the author
// wrote it in and whatever the target language makes of the characters: a quote
// of either kind, a backslash, a `$`, a `\(`, a control character and a
// character past the Basic Multilingual Plane each arrive as themselves.
#[test]
fn static_string_literal_holds_the_text_its_escapes_denote() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticStringLiteralPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_string_literal.json"
            ),
        );
    });
}

// A bytes variable is held to the bytes it declares, as a string is to its UTF-8
// bytes: an assignment past the bound writes nothing, raises `error.execution`
// and ends its block. It is saved as its byte-exact Latin-1 text, which is what
// the scenario reads it back as.
#[test]
fn static_bytes_holds_a_byte_string_to_its_bound() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticBytesPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_bytes.json"
            ),
        );
    });
}

// An event's payload carries an enum field, the variant's declared name: a guard
// compares it to a variant and an assignment stores it in a variable of the enum.
#[test]
fn static_payload_enum_reads_a_variant_the_event_names() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticPayloadEnumPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_payload_enum.json"
            ),
        );
    });
}

// An event's payload carries an enum field beside a list of records its schema's
// second revision added: the field is a value of its enum there too, compared to a
// variant and to a variable of the enum and stored in that variable.
#[test]
fn static_payload_enum_grown_reads_the_variant_beside_a_list() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticPayloadEnumGrownPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_payload_enum_grown.json"
            ),
        );
    });
}

// The payload of the event a transition is on is carried on as the <param>s of
// a <send>: an enum field as the name its enum declares and an integer, read
// where the send runs.
#[test]
fn static_payload_relay_carries_on_what_its_event_carried() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticPayloadRelayPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_payload_relay.json"
            ),
        );
    });
}

// An enum value as a <param> crosses as the name its enum declares for it: a
// variable, a field of a record variable and a conditional, sent and read back
// through the schema.
#[test]
fn static_wire_enum_carries_the_name_its_enum_declares() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticWireEnumPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_wire_enum.json"
            ),
        );
    });
}

#[test]
fn static_payload_reads_the_fields_of_its_event() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticPayloadPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_payload.json"
            ),
        );
    });
}

// Values that may be absent (docs/adr/0055): set, cleared, tested, read where a
// test proves them present, read with a default evaluated only when absent,
// compared, and carried by a payload, a <send> and a <donedata> as `null`. Read
// back through its saved state, which holds an absent value as `null`.
#[test]
fn static_optional_holds_tests_reads_and_carries_a_value_that_may_be_absent() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticOptionalPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_optional.json"
            ),
        );
    });
}

// A record that may be absent (docs/adr/0055, step 9): taken whole from a payload, a
// record variable and a list's element, read and written field by field only where a
// test proves it present, made absent by `null`, and answered by an algorithm. Read
// back through its saved state, which holds an absent record as `null` and a present
// one as the object its fields make.
#[test]
fn static_optional_record_holds_reads_and_writes_a_record_that_may_be_absent() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticOptionalRecordPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_optional_record.json"
            ),
        );
    });
}

// A statechart hands algorithms values that may be absent and holds the ones they
// give back (docs/adr/0055): a list of records whose day may be absent, ordered,
// filtered and summed, an optional day handed in and taken back, `null` among
// them. Read back through its saved state, as static_optional is.
#[test]
fn static_state_algorithm_optional_hands_an_algorithm_a_value_that_may_be_absent() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticStateAlgorithmOptionalPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_state_algorithm_optional.json"
            ),
        );
    });
}

// A log replayed through a revision that widened a field (docs/adr/0055,
// section 6): an entry written when the day was an int64 reads it present, one
// written after carries `null` for an absent day, a reminder the later revision
// added with no default reads absent where an entry lacks it, and an entry that
// lacks the day, a field of the first revision, is refused.
#[test]
fn static_optional_widened_reads_an_older_entry_present_and_a_newer_null_absent() {
    on_a_stack_the_machine_fits(|| {
        replay(
            Engine::new(StaticOptionalWidenedPolicy::new()),
            |engine| engine.save().expect("saves"),
            include_str!(
                "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios/static_optional_widened.json"
            ),
        );
    });
}

// A run of several machines, one machine at a time. The scenarios below are a
// run of the world simulation (`backends/rust/world`), written out by
// `a_world_run_is_what_every_backend_replays.rs` as what each copy of a shared
// document was given, held and sent its peers (`sent`). The Rust machine made
// them, so here they say only that the committed machine is the one that ran;
// what they are for is the other six drivers, held to the same steps.
macro_rules! a_copy_does_what_it_did_in_the_world {
    ($($test:ident: $module:ident::{$policy:ident, $persist:ident} $(@ $manual:ident)? => $scenario:literal;)*) => {$(
        #[test]
        fn $test() {
            on_a_stack_the_machine_fits(|| {
                use tree::$module::{$persist, $policy};
                #[allow(unused_mut)]
                let mut engine = Engine::new($policy::new());
                $(engine.set_clock(SceClock::$manual(0));)?
                replay(
                    engine,
                    |engine| engine.save().expect("saves"),
                    include_str!(concat!(
                        "../../../../../sce-build/tests/fixtures/",
                        $scenario
                    )),
                );
            });
        }
    )*};
}

a_copy_does_what_it_did_in_the_world! {
    presence_peer_does_what_alice_did: presence_peer_sm::{PresencePeerPolicy, PresencePeerPersist} @ Manual => "static_datamodel/scenarios/presence_peer_alice.json";
    presence_peer_does_what_bob_did: presence_peer_sm::{PresencePeerPolicy, PresencePeerPersist} @ Manual => "static_datamodel/scenarios/presence_peer_bob.json";
    presence_peer_does_what_the_hub_did: presence_peer_sm::{PresencePeerPolicy, PresencePeerPersist} @ Manual => "static_datamodel/scenarios/presence_peer_server.json";
    todo_peer_does_what_alice_did: todo_peer_sm::{TodoPeerPolicy, TodoPeerPersist} => "static_datamodel/scenarios/todo_peer_alice.json";
    todo_peer_does_what_bob_did: todo_peer_sm::{TodoPeerPolicy, TodoPeerPersist} => "static_datamodel/scenarios/todo_peer_bob.json";
    todo_peer_does_what_carol_did: todo_peer_sm::{TodoPeerPolicy, TodoPeerPersist} => "static_datamodel/scenarios/todo_peer_carol.json";
    sheet_peer_does_what_alice_did: sheet_peer_sm::{SheetPeerPolicy, SheetPeerPersist} => "static_datamodel/scenarios/sheet_peer_alice.json";
    sheet_peer_does_what_bob_did: sheet_peer_sm::{SheetPeerPolicy, SheetPeerPersist} => "static_datamodel/scenarios/sheet_peer_bob.json";
    sheet_peer_does_what_the_hub_did: sheet_peer_sm::{SheetPeerPolicy, SheetPeerPersist} => "static_datamodel/scenarios/sheet_peer_server.json";
    // The standard shared record list's own scenarios are not a world run but written
    // with a model of the list; the world test holds the list to the to-do afternoon in
    // its own process. They are replayed the same way.
    record_list_is_a_persons_copy: record_list_sm::{RecordListPolicy, RecordListPersist} => "static_datamodel/scenarios/record_list_person.json";
    record_list_started_by_a_host_tells_no_parent: record_list_sm::{RecordListPolicy, RecordListPersist} => "static_datamodel/scenarios/record_list_alone.json";
    // A copy given no Mesh router (`"router": false`) keeps every change it makes:
    // what it does to itself is queued before a send to a peer fails (docs/adr/0046).
    record_list_holds_its_changes_with_no_router: record_list_sm::{RecordListPolicy, RecordListPersist} => "static_datamodel/scenarios/record_list_offline.json";
    // A change is one unit and one message: staged, stamped once, taken in whole, and
    // sent whole as `record_list.change`, which a peer takes in whole (docs/adr/0085).
    record_list_takes_a_change_as_one_unit: record_list_sm::{RecordListPolicy, RecordListPersist} => "static_datamodel/scenarios/record_list_change.json";
    // A field is emptied and a row retired by writing over what the copy has seen, and
    // a write it had not seen stays (docs/adr/0046).
    record_list_clears_a_field_and_retires_a_row: record_list_sm::{RecordListPolicy, RecordListPersist} => "static_datamodel/scenarios/record_list_retire.json";
    // A change and the one it writes over, given in their causal order, the only order
    // the list's delivery layer gives (docs/adr/0085, section 9.3).
    record_list_takes_a_change_after_the_one_it_writes_over: record_list_sm::{RecordListPolicy, RecordListPersist} => "static_datamodel/scenarios/record_list_out_of_causal_order_is_not_given.json";
    // A copy that keeps a journal offers each change to its host and takes it in at the
    // verdict of its delivery layer, reporting the outcome (docs/adr/0083, docs/adr/0093).
    record_list_offers_each_change_to_its_journal: record_list_sm::{RecordListPolicy, RecordListPersist} => "static_datamodel/scenarios/record_list_journal.json";
    // A change taken in provisionally is confirmed or withdrawn by its undo record, the
    // suffix after it with it, latest first (docs/adr/0093, section 3.4).
    record_list_withdraws_a_provisional_change_by_its_undo_record: record_list_sm::{RecordListPolicy, RecordListPersist} => "static_datamodel/scenarios/record_list_provisional.json";
    // The host's word of the highest own stamp its layer holds raises the clock, and
    // the next stamp is after it (docs/adr/0093, section 4.3).
    record_list_is_raised_to_its_own_highest_stamp: record_list_sm::{RecordListPolicy, RecordListPersist} => "static_datamodel/scenarios/record_list_raise.json";
    // A copy built again is given back what was made, whole, and sends nothing while it
    // is (docs/adr/0083, section 1.5; docs/adr/0085, section 7.2).
    record_list_is_built_again_by_recall: record_list_sm::{RecordListPolicy, RecordListPersist} => "static_datamodel/scenarios/record_list_recall.json";
    // A stable state is handed over, then the changes after its cut (docs/adr/0085,
    // section 4.4).
    record_list_is_built_again_from_a_stable_state: record_list_sm::{RecordListPolicy, RecordListPersist} => "static_datamodel/scenarios/record_list_restore.json";
}
