// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// datamodel="sce-static" (docs/SCE_ACCEPTED_SUBSET.md §2.15) — scenarios
// every backend that lowers the model replays, the twin of the Rust
// `tests/static_scenarios.rs`.
//
// A scenario (sce-build/tests/fixtures/static_datamodel/scenarios/*.json) is
// data: a list of steps, each an external event with its payload and what
// the machine must hold after it runs to quiescence — its current state and
// any of its variables. What the machine holds is read from its saved state,
// the text every backend saves byte for byte, so one scenario judges every
// backend by the same answer and needs no per-type glue.
//
// The replay is `:sce-kotlin-scenarios` (`com.sce.scenarios.replay`), the one a
// build outside this repository holds its own machines to the same scenarios
// with; this class is the driver of each machine here. An event name no event of
// the machine matches is refused by the Rust and Go twins, which ask the
// machine's own lookup unless the step says `"dropped": true`; here that lookup
// is not public, and a step whose event were dropped would fail on the state it
// expects — or, for a step that expects the drop, on the variables it says did
// not move.

package com.sce.integration

import com.sce.integration.static_datamodel.static_block_ends.StaticBlockEndsStateMachine
import com.sce.integration.static_datamodel.static_block_ends_list.StaticBlockEndsListStateMachine
import com.sce.integration.static_datamodel.static_bytes.StaticBytesStateMachine
import com.sce.integration.static_datamodel.static_bytes_wire.StaticBytesWireStateMachine
import com.sce.integration.static_datamodel.static_cancel_expr.StaticCancelExprStateMachine
import com.sce.integration.static_datamodel.static_child_host.RecordingStaticChildHostActions
import com.sce.integration.static_datamodel.static_child_host.RecordingStaticChildHostSceSynthInvokeWorkerActions
import com.sce.integration.static_datamodel.static_child_host.StaticChildHostStateMachine
import com.sce.integration.static_datamodel.static_child_host_hybrid.RecordingStaticChildHostHybridActions
import com.sce.integration.static_datamodel.static_child_host_hybrid.RecordingStaticHostedFirstActions
import com.sce.integration.static_datamodel.static_child_host_hybrid.RecordingStaticHostedSecondActions
import com.sce.integration.static_datamodel.static_child_host_hybrid.StaticChildHostHybridStateMachine
import com.sce.integration.static_datamodel.static_child_mesh.StaticChildMeshStateMachine
import com.sce.integration.static_datamodel.static_composed_content.StaticComposedContentStateMachine
import com.sce.integration.static_datamodel.static_composed_payload.StaticComposedPayloadStateMachine
import com.sce.integration.static_datamodel.static_composed_relay.StaticComposedRelayStateMachine
import com.sce.integration.static_datamodel.static_counter.StaticCounterStateMachine
import com.sce.integration.static_datamodel.static_donedata.StaticDonedataStateMachine
import com.sce.integration.static_datamodel.static_donedata_content.StaticDonedataContentStateMachine
import com.sce.integration.static_datamodel.static_donedata_record.StaticDonedataRecordStateMachine
import com.sce.integration.static_datamodel.static_enum.StaticEnumStateMachine
import com.sce.integration.static_datamodel.static_enum_number.StaticEnumNumberStateMachine
import com.sce.integration.static_datamodel.static_event_arrival.StaticEventArrivalStateMachine
import com.sce.integration.static_datamodel.static_event_wildcard.StaticEventWildcardStateMachine
import com.sce.integration.static_datamodel.static_foreach.StaticForeachStateMachine
import com.sce.integration.static_datamodel.static_forge_calls.StaticForgeCallsStateMachine
import com.sce.integration.static_datamodel.static_history.StaticHistoryStateMachine
import com.sce.integration.static_datamodel.static_host_call.RecordingStaticHostCallActions
import com.sce.integration.static_datamodel.static_host_call.StaticHostCallStateMachine
import com.sce.integration.static_datamodel.static_host_duty.RecordingStaticHostDutyActions
import com.sce.integration.static_datamodel.static_host_duty.StaticHostDutyStateMachine
import com.sce.integration.static_datamodel.static_invoke.StaticInvokeStateMachine
import com.sce.integration.static_datamodel.static_invoke_channels.StaticInvokeChannelsStateMachine
import com.sce.integration.static_datamodel.static_invoke_optional.StaticInvokeOptionalStateMachine
import com.sce.integration.static_datamodel.static_invoke_params.StaticInvokeParamsStateMachine
import com.sce.integration.static_datamodel.static_invoke_tree.StaticInvokeTreeStateMachine
import com.sce.integration.static_datamodel.static_invoke_string.StaticInvokeStringStateMachine
import com.sce.integration.static_datamodel.static_lease.RecordingStaticLeaseActions
import com.sce.integration.static_datamodel.static_lease.StaticLeaseStateMachine
import com.sce.integration.static_datamodel.static_lift.StaticLiftStateMachine
import com.sce.integration.static_datamodel.static_lift_list.StaticLiftListStateMachine
import com.sce.integration.static_datamodel.static_list.StaticListStateMachine
import com.sce.integration.static_datamodel.static_list_assign.StaticListAssignStateMachine
import com.sce.integration.static_datamodel.static_list_index.StaticListIndexStateMachine
import com.sce.integration.static_datamodel.static_optional.StaticOptionalStateMachine
import com.sce.integration.static_datamodel.static_optional_list_payload.StaticOptionalListPayloadStateMachine
import com.sce.integration.static_datamodel.static_optional_record.StaticOptionalRecordStateMachine
import com.sce.integration.static_datamodel.static_optional_widened.StaticOptionalWidenedStateMachine
import com.sce.integration.static_datamodel.static_overflow.StaticOverflowStateMachine
import com.sce.integration.static_datamodel.static_payload.StaticPayloadStateMachine
import com.sce.integration.static_datamodel.static_payload_bytes.StaticPayloadBytesStateMachine
import com.sce.integration.static_datamodel.static_payload_enum.StaticPayloadEnumStateMachine
import com.sce.integration.static_datamodel.static_payload_enum_grown.StaticPayloadEnumGrownStateMachine
import com.sce.integration.static_datamodel.static_payload_relay.StaticPayloadRelayStateMachine
import com.sce.integration.static_datamodel.static_real.StaticRealStateMachine
import com.sce.integration.static_datamodel.static_real32.StaticReal32StateMachine
import com.sce.integration.static_datamodel.static_list_call.StaticListCallStateMachine
import com.sce.integration.static_datamodel.static_record.StaticRecordStateMachine
import com.sce.integration.static_datamodel.static_record_call.StaticRecordCallStateMachine
import com.sce.integration.static_datamodel.static_record_fields.StaticRecordFieldsStateMachine
import com.sce.integration.static_datamodel.static_record_enum.StaticRecordEnumStateMachine
import com.sce.integration.static_datamodel.static_record_list.StaticRecordListStateMachine
import com.sce.integration.static_datamodel.static_record_list_fields.StaticRecordListFieldsStateMachine
import com.sce.integration.static_datamodel.static_record_list_index.StaticRecordListIndexStateMachine
import com.sce.integration.static_datamodel.static_record_real.StaticRecordRealStateMachine
import com.sce.integration.static_datamodel.static_record_real32.StaticRecordReal32StateMachine
import com.sce.integration.static_datamodel.static_send_content.StaticSendContentStateMachine
import com.sce.integration.static_datamodel.static_send_delay.StaticSendDelayStateMachine
import com.sce.integration.static_datamodel.static_send_event.StaticSendEventStateMachine
import com.sce.integration.static_datamodel.static_send_idlocation.StaticSendIdlocationStateMachine
import com.sce.integration.static_datamodel.static_send_namelist.StaticSendNamelistStateMachine
import com.sce.integration.static_datamodel.static_send_params.StaticSendParamsStateMachine
import com.sce.integration.static_datamodel.static_send_target.StaticSendTargetStateMachine
import com.sce.integration.static_datamodel.static_send_type.StaticSendTypeStateMachine
import com.sce.integration.static_datamodel.static_record_bytes.StaticRecordBytesStateMachine
import com.sce.integration.static_datamodel.static_record_string.StaticRecordStringStateMachine
import com.sce.integration.static_datamodel.static_regexp.StaticRegexpStateMachine
import com.sce.integration.static_datamodel.static_render.StaticRenderStateMachine
import com.sce.integration.static_datamodel.static_schema_revision.StaticSchemaRevisionStateMachine
import com.sce.integration.static_datamodel.static_state_algorithm.StaticStateAlgorithmStateMachine
import com.sce.integration.static_datamodel.static_state_algorithm_enum.StaticStateAlgorithmEnumStateMachine
import com.sce.integration.static_datamodel.static_state_algorithm_optional.StaticStateAlgorithmOptionalStateMachine
import com.sce.integration.static_datamodel.static_string_capacity.StaticStringCapacityStateMachine
import com.sce.integration.static_datamodel.static_string_literal.StaticStringLiteralStateMachine
import com.sce.integration.static_datamodel.static_text_record.StaticTextRecordStateMachine
import com.sce.integration.static_datamodel.static_timers.StaticTimersStateMachine
import com.sce.integration.static_datamodel.static_union.StaticUnionStateMachine
import com.sce.integration.static_datamodel.static_whole_field.StaticWholeFieldStateMachine
import com.sce.integration.static_datamodel.static_whole_payload.StaticWholePayloadStateMachine
import com.sce.integration.static_datamodel.static_wire_wide.StaticWireWideStateMachine
import com.sce.integration.static_datamodel.static_wire_enum.StaticWireEnumStateMachine
import com.sce.integration.static_datamodel.static_wrapping_counter.StaticWrappingCounterStateMachine
import com.sce.integration.static_datamodel.presence_peer.PresencePeerStateMachine
import com.sce.integration.static_datamodel.record_list.RecordListStateMachine
import com.sce.integration.static_datamodel.record_list_parent.RecordListParentStateMachine
import com.sce.integration.static_datamodel.sheet_peer.SheetPeerStateMachine
import com.sce.integration.static_datamodel.sync_client.SyncClientStateMachine
import com.sce.integration.static_datamodel.todo_peer.TodoPeerStateMachine
import com.sce.runtime.EventMetadata
import com.sce.runtime.ManualClock
import com.sce.scenarios.ChildHosts
import com.sce.scenarios.ChildRouters
import com.sce.scenarios.RecordedSends
import com.sce.scenarios.SETTLE_TICKS
import com.sce.scenarios.hostCall
import com.sce.scenarios.parseScenario
import com.sce.scenarios.replay
import com.sce.scenarios.routed
import java.io.File
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonPrimitive
import org.junit.jupiter.api.DisplayName
import org.junit.jupiter.api.Test

/**
 * What `static_host_call` asked of its host since this was last called, oldest
 * first, each as a scenario's `host_calls` writes it: the name the document
 * gives the action and its arguments in the order the document gives them. Also
 * the driver of the traced replay of its scenario
 * (`com.sce.formal.ARunOfAScenarioIsABehaviourOfItsModelTest`).
 */
internal fun staticHostCallCalls(host: RecordingStaticHostCallActions): () -> List<JsonElement> = {
    val fresh =
        host.calls.map { call ->
            when (call) {
                is RecordingStaticHostCallActions.Call.ShowAttempts ->
                    hostCall("showAttempts", JsonPrimitive(call.count.toLong()), JsonPrimitive(call.exhausted))
                // An argument that may be absent is a nullable, which is `null` in the call a
                // scenario states when it is (docs/adr/0055, step 10): the overloads of
                // `JsonPrimitive` that take a nullable answer `JsonNull` for it.
                is RecordingStaticHostCallActions.Call.ShowDue ->
                    hostCall("showDue", JsonPrimitive(call.day?.toLong()), JsonPrimitive(call.urgent))
            }
        }
    host.clear()
    fresh
}

@DisplayName("StaticScenario — sce-static machines replay the scenarios every backend replays (Kotlin AOT)")
class StaticScenarioTest {

    private fun repoRoot(): File =
        generateSequence(File(System.getProperty("user.dir")).absoluteFile) { it.parentFile }
            .first { File(it, "sce-build").isDirectory }

    private fun scenario(machine: String): JsonObject =
        parseScenario(
            File(repoRoot(), "sce-build/tests/fixtures/static_datamodel/scenarios/$machine.json").readText(),
        )

    /**
     * What `static_host_duty` asked of its host since this was last called, oldest
     * first, each as a scenario's `host_calls` writes it. None of its actions takes
     * an argument.
     */
    private fun staticHostDutyCalls(host: RecordingStaticHostDutyActions): () -> List<JsonElement> = {
        val fresh =
            host.calls.map { call ->
                val action =
                    when (call) {
                        RecordingStaticHostDutyActions.Call.StartKeepalive -> "start_keepalive"
                        RecordingStaticHostDutyActions.Call.NoteEngaged -> "note_engaged"
                        RecordingStaticHostDutyActions.Call.StopKeepalive -> "stop_keepalive"
                    }
                hostCall(action)
            }
        host.clear()
        fresh
    }

    /** What a `worker` child of `static_child_host` recorded, read and forgotten. */
    private fun workerCalls(host: RecordingStaticChildHostSceSynthInvokeWorkerActions): List<JsonElement> {
        val fresh =
            host.calls.map { call ->
                when (call) {
                    is RecordingStaticChildHostSceSynthInvokeWorkerActions.Call.Started -> hostCall("started")
                    is RecordingStaticChildHostSceSynthInvokeWorkerActions.Call.Finished ->
                        hostCall("finished", JsonPrimitive(call.steps.toLong()))
                }
            }
        host.clear()
        return fresh
    }

    /** What a first candidate of `static_child_host_hybrid` recorded, read and forgotten. */
    private fun firstCalls(host: RecordingStaticHostedFirstActions): List<JsonElement> {
        val fresh =
            host.calls.map { call ->
                when (call) {
                    is RecordingStaticHostedFirstActions.Call.FirstRan -> hostCall("first_ran")
                }
            }
        host.clear()
        return fresh
    }

    /** What a second candidate of `static_child_host_hybrid` recorded, read and forgotten. */
    private fun secondCalls(host: RecordingStaticHostedSecondActions): List<JsonElement> {
        val fresh =
            host.calls.map { call ->
                when (call) {
                    is RecordingStaticHostedSecondActions.Call.SecondRan -> hostCall("second_ran")
                }
            }
        host.clear()
        return fresh
    }

    @Test
    fun syncClientRunsItsScenario() {
        val sm = SyncClientStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("sync_client"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticCounterCountsToTheFlagAndLetsGo() {
        val sm = StaticCounterStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_counter"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // An event arrives by name from outside the document, so the names it can
    // arrive under are open (§scxml-3.12.1): a name the document never writes
    // reaches the transition whose descriptor is a token prefix of it, and one no
    // descriptor matches is dropped.
    @Test
    fun staticEventArrivalDeliversANameTheDocumentDoesNotWrite() {
        val sm = StaticEventArrivalStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_event_arrival"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // ...and where the document listens with `event="*"`, a name no descriptor it
    // writes extends is delivered as the wildcard event instead of being dropped.
    @Test
    fun staticEventWildcardTakesANameTheDocumentDoesNotWrite() {
        val sm = StaticEventWildcardStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_event_wildcard"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A top-level final's <donedata> params are read from the machine's fields
    // when it is entered, and the pair whose value does not fit is left out.
    @Test
    fun staticDonedataHandsTheDoneEventItsParams() {
        val sm = StaticDonedataStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_donedata"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                donedata = { sm.donedataAtFinal() },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A byte string crosses a <param> and a <donedata> as its byte-exact Latin-1 text:
    // sent to itself and read back through the typed payload, and carried by the
    // done event's data.
    @Test
    fun staticBytesWireCarriesAByteStringAsItsLatin1Text() {
        val sm = StaticBytesWireStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_bytes_wire"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                donedata = { sm.donedataAtFinal() },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A top-level final whose <donedata> names a record in its `<content expr>`
    // hands its done event the pairs of the record's fields, read when the state
    // is entered.
    @Test
    fun staticDonedataRecordIsThePairsOfItsFields() {
        val sm = StaticDonedataRecordStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_donedata_record"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                donedata = { sm.donedataAtFinal() },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A top-level final whose <donedata> is inline <content> hands its done event
    // the text as the string it spells, with no script engine to read it as a number.
    @Test
    fun staticDonedataContentIsTheTextItSpells() {
        val sm = StaticDonedataContentStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_donedata_content"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                donedata = { sm.donedataAtFinal() },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A top-level final whose <donedata> carries a <content expr> that names one
    // value hands its done event that value as its whole data: a number as its
    // digits, a string quoted, and one that cannot be computed as the empty string.
    @Test
    fun staticDonedataContentThatNamesAValueIsTheWholeData() {
        replayDonedataContent(scenario("static_donedata_content_value"))
        replayDonedataContent(scenario("static_donedata_content_text"))
        replayDonedataContent(scenario("static_donedata_content_lost"))
    }

    /** One run of `static_donedata_content`, on a machine of its own. */
    private fun replayDonedataContent(scenario: JsonObject) {
        val sm = StaticDonedataContentStateMachine()
        sm.initialize()
        try {
            replay(
                scenario,
                send = { event, data -> sm.sendEventByName(event, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                donedata = { sm.donedataAtFinal() },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticCounterCountsToItsBound() {
        val sm = StaticCounterStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_counter_bound"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticOverflowKeepsItsValueAndSaysSo() {
        val sm = StaticOverflowStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_overflow"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticWrappingCounterWrapsAndSaturatesAndRaisesNothing() {
        val sm = StaticWrappingCounterStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_wrapping_counter"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticBlockEndsAtTheErrorThatEndsIt() {
        val sm = StaticBlockEndsStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_block_ends"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticBlockEndsListEndsAtAFullList() {
        val sm = StaticBlockEndsListStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_block_ends_list"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticListFillsToItsCapacityAndIsEmptied() {
        val sm = StaticListStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_list"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticListAssignTakesWhatAnAlgorithmReturnsWhole() {
        val sm = StaticListAssignStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_list_assign"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticListIndexReadsAnElementAndRefusesOneThatIsNotThere() {
        val sm = StaticListIndexStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_list_index"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticRecordStepsNoFurtherThanTheMonthAllows() {
        val sm = StaticRecordStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_record"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticListCallHandsAListToAnAlgorithmToBeRead() {
        val sm = StaticListCallStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_list_call"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticRecordCallHandsARecordToAnAlgorithmAndTakesItBackWhole() {
        val sm = StaticRecordCallStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_record_call"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticRecordFieldsUpdatesARecordAFieldAtATime() {
        val sm = StaticRecordFieldsStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_record_fields"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A record's field takes a list whole from a call of an algorithm and from a list
    // variable, and keeps what it held where the call fails (docs/adr/0223, D1 to D3).
    @Test
    fun staticWholeFieldTakesAListWholeIntoARecordsField() {
        val sm = StaticWholeFieldStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_whole_field"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A record whose schema holds a list is filled from a typed payload a field at a
    // time, the list among them, each written through the record the machine holds.
    @Test
    fun staticRecordListFieldsFillsARecordWhoseSchemaHoldsAListAFieldAtATime() {
        val sm = StaticRecordListFieldsStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_record_list_fields"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticRecordEnumHoldsAnEnumInAFieldOfARecord() {
        val sm = StaticRecordEnumStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_record_enum"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // docs/adr/0055: a value that may be absent is held in a variable, a record's
    // field and a list of records, carried by a payload, a send and the done data
    // as `null` or a value, read only where a test proves it present, compared
    // totally, and read with a default evaluated only where it is absent. Read
    // back through its saved state, which holds an absent value as `null`.
    @Test
    fun staticOptionalHoldsTestsAndReadsAValueThatMayBeAbsent() {
        val sm = StaticOptionalStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_optional"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                donedata = { sm.donedataAtFinal() },
            )
        } finally {
            sm.cleanup()
        }
    }

    // docs/adr/0055, step 9: a record that may be absent. `pick` starts at `null`,
    // takes a whole record from a payload, a record variable and a list's element,
    // is read and written as `pick.value.<field>` only where a test proves it
    // present, is made absent by `null`, and `found` takes what an algorithm
    // answers, the first item of the list that holds at least 5 or an absent
    // record. Read back through its saved state, which holds an absent record as
    // `null` and a present one as the object of its fields.
    @Test
    fun staticOptionalRecordHoldsReadsAndWritesARecordThatMayBeAbsent() {
        val sm = StaticOptionalRecordStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_optional_record"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // docs/adr/0055, section 6: a log replayed through a revision that widened a
    // field. An entry written when the day was an int64 reads it present, one
    // written after carries `null` for an absent day, a reminder the later
    // revision added with no default reads absent where an entry lacks it, and an
    // entry that lacks the day, a field of the first revision, is refused.
    @Test
    fun staticOptionalWidenedReadsAnOlderEntryPresentAndANewerNullAbsent() {
        val sm = StaticOptionalWidenedStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_optional_widened"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticRecordReal32HoldsASingleFieldAsTheSingleNearestThePayload() {
        val sm = StaticRecordReal32StateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_record_real32"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticRecordRealHoldsARealFieldToTheBit() {
        val sm = StaticRecordRealStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_record_real"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticRecordListAppendsARecordWholeAndWalksItByField() {
        val sm = StaticRecordListStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_record_list"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticRecordListIndexReadsAFieldOfTheElementItIndexes() {
        val sm = StaticRecordListIndexStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_record_list_index"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The payload of an event is a record of its schema taken whole: it replaces a
    // record variable in one assignment and is appended whole to a list.
    // A 64-bit integer crosses a `<send>`'s `<param>` as the text of its digits and is
    // read back from it: the low digits of a value past 2^53 are the ones that were
    // sent, and a number past 2^53 - 1 is refused where it is read.
    @Test
    fun staticWireWideCarriesA64BitIntegerAsItsDigits() {
        val sm = StaticWireWideStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_wire_wide"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // docs/adr/0087, section 9.1: a text read into a record of a schema, or its
    // refusal kept as a record of the standard refusal document, the same code,
    // pointer and bound on every lane.
    @Test
    fun staticLiftReadsATextIntoARecordOrKeepsItsRefusal() {
        val sm = StaticLiftStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_lift"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // docs/adr/0092, sections 4 and 6.1: a payload that holds a union, read by testing
    // its tag, at the top, in a list and where it may be absent; a union variable built
    // where it is declared and written where its case is proven, one that may be absent
    // taking a union whole, and a text lifted into a union or its refusal kept. The step
    // that restores saves the machine, discards it and restores it, every union read
    // back from the saved state by its tag (section 6.1 item 7).
    @Test
    fun staticUnionReadsAPayloadByItsTagAndRestoresEveryUnion() {
        var sm = StaticUnionStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_union"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                restore = { saved ->
                    val next = StaticUnionStateMachine()
                    next.restore(com.sce.runtime.SavedState.fromJson(saved.toJson()))
                    sm.cleanup()
                    sm = next
                },
            )
        } finally {
            sm.cleanup()
        }
    }

    // docs/adr/0087, "Landing order" item 8: a text read into a record that holds a
    // list of records, or its refusal kept, at every depth of the record: the list's
    // counts, a field of an item, and a container opened past the deepest the record
    // holds. Each step's variables are read from the saved state, so the record is
    // written and read back by its type too.
    @Test
    fun staticLiftListReadsATextIntoARecordThatHoldsAList() {
        val sm = StaticLiftListStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_lift_list"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // docs/adr/0087, section 3.1: a text template rendered into a string variable,
    // the same text on every lane, an untrusted text fenced with every marker
    // removed, and a hole that fails writing nothing.
    @Test
    fun staticRenderPutsEachHoleIntoTheVariableThatHoldsTheText() {
        val sm = StaticRenderStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_render"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticWholePayloadIsTakenWholeAsARecord() {
        val sm = StaticWholePayloadStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_whole_payload"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A delivery written against an earlier revision of a schema that grew lacks
    // the fields a later revision added, and takes their defaults; a delivery that
    // lacks a field of the first revision is refused, and a field the schema does
    // not name is not read.
    @Test
    fun staticSchemaRevisionTakesTheDefaultsOfTheFieldsAddedSince() {
        val sm = StaticSchemaRevisionStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_schema_revision"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // An enum value as a <param> crosses as the name its enum declares for it: a
    // variable, a field of a record variable and a conditional, sent and read back
    // through the schema.
    @Test
    fun staticWireEnumCarriesTheNameItsEnumDeclares() {
        val sm = StaticWireEnumStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_wire_enum"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticForeachWalksAListAndAFailingBodyEndsTheBlock() {
        val sm = StaticForeachStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_foreach"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A native host action takes the machine's variables as typed arguments, each
    // read when the call is made, and the generated recording host is what the
    // scenario's `host_calls` are read from: one call per entry of `idle`, with the
    // datamodel as it stood.
    @Test
    fun staticHostCallTellsItsHostWhatTheDatamodelHeld() {
        val host = RecordingStaticHostCallActions()
        val sm = StaticHostCallStateMachine(host)
        sm.initialize()
        try {
            replay(
                scenario("static_host_call"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                hostCalls = staticHostCallCalls(host),
            )
        } finally {
            sm.cleanup()
        }
    }

    // A duty is taken on entering `engaged` and given back on leaving it, beside a
    // notice. The recording host simulates, so the machine is built for it on
    // purpose (docs/adr/0038): the scenario's `host_calls` are read from it.
    @Test
    fun staticHostDutyTakesAndReleasesItsDutyThroughItsHost() {
        val host = RecordingStaticHostDutyActions()
        val sm = StaticHostDutyStateMachine(host, acceptSimulatedHost = true)
        sm.initialize()
        try {
            replay(
                scenario("static_host_duty"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                hostCalls = staticHostDutyCalls(host),
            )
        } finally {
            sm.cleanup()
        }
    }

    // A child that declares `<sce:action>`s is built with the host its parent's host
    // answers for it, each time the invocation starts, and what the child asked of
    // that host is what the scenario's `child_hosts` holds. The parent declares no
    // act of its own: the generated recording host takes the function that answers
    // each child's host, and the book records what each of those hosts was asked.
    @Test
    fun staticChildHostGivesEachStartOfItsChildAHostOfItsOwn() {
        val children = ChildHosts()
        val sm = StaticChildHostStateMachine(
            RecordingStaticChildHostActions(
                actionsForWorkerSource = {
                    children.open("worker", null, RecordingStaticChildHostSceSynthInvokeWorkerActions(), ::workerCalls)
                },
            ),
        )
        sm.initialize()
        try {
            replay(
                scenario("static_child_host"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                childHosts = children::take,
            )
        } finally {
            sm.cleanup()
        }
    }

    // A hybrid `<invoke>` is given the host answered for the candidate it starts, and
    // for no other.
    @Test
    fun staticChildHostHybridGivesACandidateTheHostAnsweredForIt() {
        val children = ChildHosts()
        val sm = StaticChildHostHybridStateMachine(
            RecordingStaticChildHostHybridActions(
                actionsForWork0jStaticHostedFirstSource = {
                    children.open("work", "static_hosted_first", RecordingStaticHostedFirstActions(), ::firstCalls)
                },
                actionsForWork0jStaticHostedSecondSource = {
                    children.open("work", "static_hosted_second", RecordingStaticHostedSecondActions(), ::secondCalls)
                },
            ),
        )
        sm.initialize()
        try {
            replay(
                scenario("static_child_host_hybrid"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                childHosts = children::take,
            )
        } finally {
            sm.cleanup()
        }
    }

    // A child session an <invoke> started is driven through its parent by
    // autoforward, takes the events it waits for in order, and its end reaches the
    // parent as `done.invoke`, which the parent counts. The machine needs `tick`,
    // and the engine reports no point at which it has settled: a child takes an
    // event in one round and its end reaches the parent in the next.
    @Test
    fun staticInvokeCountsTheRunOfTheChildItDrives() {
        val sm = StaticInvokeStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_invoke"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // docs/adr/0045, section 8: a step that `restore`s saves the machine, discards
    // it and restores it from the text before the step's event, so the scenario
    // states what the restored tree does next. The machine the driver holds is the
    // one the closures name, so a restore puts the new one in its place.
    @Test
    fun staticInvokeTreeRestoresBetweenItsSteps() {
        var sm = StaticInvokeTreeStateMachine(sessionId = "fixture-root", incarnation = FIXTURE_INCARNATION)
        sm.clock = ManualClock(0)
        sm.initialize()
        try {
            replay(
                scenario("static_invoke_tree"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                restore = { saved ->
                    val next = StaticInvokeTreeStateMachine()
                    next.clock = ManualClock(0)
                    next.restore(com.sce.runtime.SavedState.fromJson(saved.toJson()))
                    sm.cleanup()
                    sm = next
                },
            )
        } finally {
            sm.cleanup()
        }
    }

    // One document started four times at once by `src`, each start handed its
    // camera's number: the machine tells the four apart by the id it sends to, the
    // number each sends back and the id each ends under, and lets one recover at a
    // time. A channel handed N ends at its (N+1)th fault, which only a child that
    // holds its own number and its own count does.
    @Test
    fun staticInvokeChannelsTellsFourChildrenOfOneDocumentApart() {
        val sm = StaticInvokeChannelsStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_invoke_channels"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The same story with the tree saved and restored between steps
    // (docs/adr/0045): each of the four sessions is resumed under its own invoke id
    // where it stood, with the number it was handed and the faults it took.
    @Test
    fun staticInvokeChannelsResumesEachChildOfOneDocumentWhereItStood() {
        var sm = StaticInvokeChannelsStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_invoke_channels_restored"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                restore = { saved ->
                    val next = StaticInvokeChannelsStateMachine()
                    next.restore(com.sce.runtime.SavedState.fromJson(saved.toJson()))
                    sm.cleanup()
                    sm = next
                },
            )
        } finally {
            sm.cleanup()
        }
    }

    // An <invoke> hands its child the values its <param>s and `namelist` name, as
    // they stand when the invoke executes, after the entry actions, and once.
    @Test
    fun staticInvokeParamsHandsTheChildItsValuesOnce() {
        val sm = StaticInvokeParamsStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_invoke_params"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A string an <invoke> hands its child is held to the bound the child declared,
    // in bytes: a value past it is left out and raises `error.execution`, and the
    // child still starts.
    @Test
    fun staticInvokeStringHoldsAHandedStringToTheChildsBound() {
        val sm = StaticInvokeStringStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_invoke_string"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A child's variable of `optional<T>` is handed the whole optional value its
    // <param> computes (docs/adr/0055, step 10): a value of `T` present, `null` and
    // an absent variable absent, and one past the bound the child declared left out.
    @Test
    fun staticInvokeOptionalHandsAChildAnOptionalValue() {
        val sm = StaticInvokeOptionalStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_invoke_optional"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // Leaving the state that holds an <invoke> cancels the child, which then ends
    // nothing and counts nothing.
    @Test
    fun staticInvokeAbortCancelsTheChildWithTheStateThatHoldsIt() {
        val sm = StaticInvokeStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_invoke_abort"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A <history> remembers what its parent held when it was left, and entering
    // it brings that back: the shallow one the child that was active, the deep
    // one the atomic states below, and a deep one of a <parallel> both regions at
    // once. The scenario states the whole active configuration of each step.
    @Test
    fun staticHistoryBringsBackWhatItsParentHeld() {
        val sm = StaticHistoryStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_history"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticRealIsANativeBinary64Field() {
        val sm = StaticRealStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_real"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticReal32IsANativeBinary32Field() {
        val sm = StaticReal32StateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_real32"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticEnumHoldsALayoutAndTheOneItCameFrom() {
        val sm = StaticEnumStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_enum"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // docs/adr/0047: a value of an enum read as the number its variant declares and
    // a number read back as the variant that declares it; a number no variant
    // declares is error.execution.
    @Test
    fun staticEnumNumberReadsAnEnumAsItsNumberAndBack() {
        val sm = StaticEnumNumberStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_enum_number"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // docs/adr/0048: a condition, a transform, two lookups, an interpolation and a
    // validator called as `Alias(args)`; a lookup whose miss is an error fails into
    // error.execution.
    @Test
    fun staticForgeCallsCallsTheKindsThatAreFunctions() {
        val sm = StaticForgeCallsStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_forge_calls"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The `eventexpr` of a <send> is a string computed from the machine's fields
    // when the send runs, and names the event the send delivers.
    @Test
    fun staticSendEventIsNamedWhenTheSendRuns() {
        val sm = StaticSendEventStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_send_event"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The `targetexpr` of a <send> is a string computed from the machine's fields
    // when the send runs, held to the routes the document declares as `sce:targets`
    // (docs/adr/0005, decision 3): the send goes by the entry that matches, and a
    // value in none of them is error.communication with nothing sent.
    @Test
    fun staticSendTargetIsChosenAmongTheDeclaredRoutes() {
        val sm = StaticSendTargetStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_send_target"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The `typeexpr` of a <send> is a string computed from the machine's fields
    // when the send runs, held to the processors the document declares as
    // `sce:types` (docs/adr/0005, decision 3): the send is delivered by the processor
    // the matching entry names, and a value in none of them is error.execution with
    // nothing sent.
    @Test
    fun staticSendTypeIsChosenAmongTheDeclaredProcessors() {
        val sm = StaticSendTypeStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_send_type"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // docs/adr/0172, D1 to D4: a lease re-armed lazily. The machine reads its input,
    // `heard_ms`, and the instant its turn opened at, `_x.now_ms`, from the sample
    // it takes as each turn opens; the recording host answers the input the value
    // the scenario gave it last. The replay starts the machine, after it has given
    // the host the scenario's inputs, so the start's turn reads them; the machine
    // runs on a manual clock, which the scenario's `advance_ms` steps move on.
    @Test
    fun staticLeaseIsReArmedLazilyFromTheTurnsSample() {
        val host = RecordingStaticLeaseActions()
        val sm = StaticLeaseStateMachine(host)
        sm.clock = ManualClock(0)
        try {
            replay(
                scenario("static_lease"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                advanceUs = { us -> sm.advanceTimeUs(us) },
                hostCalls = {
                    val fresh =
                        host.calls.map { call ->
                            when (call) {
                                RecordingStaticLeaseActions.Call.Hear -> hostCall("hear")
                            }
                        }
                    host.clear()
                    fresh
                },
                inputs = { name, value ->
                    when (name) {
                        "heard_ms" -> host.setHeardMs(value.jsonPrimitive.content.toULong())
                        else -> error("static_lease declares no input `$name`")
                    }
                },
                start = { sm.initialize() },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The `delayexpr` of a <send> is a string computed from the machine's fields
    // when the send runs, and read as the CSS2 time it must be; the machine runs
    // on a manual clock, which the scenario's `advance_ms` and `advance_us` steps
    // move on.
    @Test
    fun staticSendDelayIsComputedWhenTheSendRuns() {
        val sm = StaticSendDelayStateMachine()
        sm.clock = ManualClock(0)
        sm.initialize()
        try {
            replay(
                scenario("static_send_delay"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                advanceUs = { us -> sm.advanceTimeUs(us) },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The `sendidexpr` of a <cancel> is a string computed from the machine's
    // fields when the cancel runs, the id of the delayed send it removes; the
    // machine runs on a manual clock, which the scenario's `advance_ms` steps
    // move on.
    @Test
    fun staticCancelRemovesTheSendItsIdNames() {
        val sm = StaticCancelExprStateMachine()
        sm.clock = ManualClock(0)
        sm.initialize()
        try {
            replay(
                scenario("static_cancel_expr"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                advanceUs = { us -> sm.advanceTimeUs(us) },
            )
        } finally {
            sm.cleanup()
        }
    }

    // Four delayed sends armed on entering a state are delivered when each is
    // due, two due the same moment in the order they were sent, and the last takes
    // the machine to its final state; the machine runs on a manual clock, which
    // the scenario's `advance_ms` steps move on.
    @Test
    fun staticTimersDeliverEachSendWhenItIsDue() {
        val sm = StaticTimersStateMachine()
        sm.clock = ManualClock(0)
        sm.initialize()
        try {
            replay(
                scenario("static_timers"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                advanceUs = { us -> sm.advanceTimeUs(us) },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The same machine stopped: a <cancel> by the id of the longest send removes
    // that one and no other, so the machine never ends.
    @Test
    fun staticTimersStopCancelsTheSendItsIdNamesAndNoOther() {
        val sm = StaticTimersStateMachine()
        sm.clock = ManualClock(0)
        sm.initialize()
        try {
            replay(
                scenario("static_timers_stop"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                advanceUs = { us -> sm.advanceTimeUs(us) },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The `idlocation` of a <send> names a string variable the machine writes the
    // id it generates for the send to, which a later <cancel sendidexpr> names;
    // the machine runs on a manual clock, which the scenario's `advance_ms` steps
    // move on.
    @Test
    fun staticSendHandsTheDocumentAnIdACancelCanName() {
        val sm = StaticSendIdlocationStateMachine()
        sm.clock = ManualClock(0)
        sm.initialize()
        try {
            replay(
                scenario("static_send_idlocation"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                advanceUs = { us -> sm.advanceTimeUs(us) },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The `<content expr>` of a <send> names a record, which crosses as the pairs
    // of its fields: a record variable and the payload of the event the
    // transition is on, taken whole.
    @Test
    fun staticSendContentCarriesTheRecordItNames() {
        val sm = StaticSendContentStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_send_content"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The `namelist` of a <send> names variables the machine holds, each carried
    // as the pair `<param name="x" expr="x"/>` it abbreviates, an enum value
    // among them as the name its enum declares.
    @Test
    fun staticSendNamelistCarriesTheVariablesItNames() {
        val sm = StaticSendNamelistStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_send_namelist"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A <send> hands its event the pairs of its <param>s, read from the machine's
    // fields when it runs; the pair whose value does not fit is left out, the
    // message still goes, and the receiver refuses it for the field it finds
    // missing.
    @Test
    fun staticSendParamsCrossAsTheTypedValuesOfTheMachine() {
        val sm = StaticSendParamsStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_send_params"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A statechart hands the algorithms the records and lists it holds, and the
    // event's own payload, and takes back what they return, written only when the
    // call succeeded and held to the bound of the variable it is written to.
    @Test
    fun staticStateAlgorithmHandsStateToAnAlgorithmAndTakesItBack() {
        val sm = StaticStateAlgorithmStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_state_algorithm"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A statechart hands the standard text algorithms the record and the list of
    // records it holds, whose text is bounded, and takes back what they return: a
    // text past the bound is refused where the payload is taken, the state as it
    // was.
    @Test
    fun staticTextRecordHandsBoundedTextToAnAlgorithmAndTakesItBack() {
        val sm = StaticTextRecordStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_text_record"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A statechart hands the algorithms records whose field is a value of an enum,
    // and a value of the enum itself, and takes back a list of those records and a
    // value of the enum: each crosses by the name its variant is declared with.
    @Test
    fun staticStateAlgorithmEnumHandsAnEnumToAnAlgorithmAndTakesItBack() {
        val sm = StaticStateAlgorithmEnumStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_state_algorithm_enum"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A statechart hands algorithms values that may be absent and holds the ones
    // they give back (docs/adr/0055): a list of records whose day may be absent,
    // ordered, filtered and summed, and an optional day handed in and taken back.
    @Test
    fun staticStateAlgorithmOptionalHandsAnAlgorithmAValueThatMayBeAbsent() {
        val sm = StaticStateAlgorithmOptionalStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_state_algorithm_optional"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A string variable is held to the UTF-8 bytes it declares, not to the
    // UTF-16 units this platform's strings are made of: an assignment past the
    // bound writes nothing, raises error.execution and ends its block.
    @Test
    fun staticStringCapacityHoldsAStringToItsBytes() {
        val sm = StaticStringCapacityStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_string_capacity"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A regular expression supplied at run time (docs/adr/0149, D3) is a text
    // the runtime checked where an event's field was read and where
    // `regexp(t)` made it: a text that is none fails the assignment, which
    // leaves the rule as it was.
    @Test
    fun staticRegexpIsCheckedWhereItIsMade() {
        val sm = StaticRegexpStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_regexp"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A string literal holds the text its escapes denote, written into the
    // Kotlin source through the Kotlin escaper: a `$` opens no template
    // expression, and a quote of either kind, a backslash, a control character
    // and a character past the Basic Multilingual Plane each arrive as
    // themselves.
    @Test
    fun staticStringLiteralHoldsTheTextItsEscapesDenote() {
        val sm = StaticStringLiteralStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_string_literal"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A bytes variable is held to the bytes it declares, as a string is to its
    // UTF-8 bytes: an assignment past the bound writes nothing, raises
    // error.execution and ends its block. It is saved as its byte-exact Latin-1
    // text, which is what the scenario reads it back as.
    @Test
    fun staticBytesHoldsAByteStringToItsBound() {
        val sm = StaticBytesStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_bytes"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A record's bytes field is held to the bytes its schema declares: an assignment
    // past the bound — from a literal or a bytes variable — writes nothing, raises
    // error.execution and ends its block, and a list of such records holds copies
    // with their bytes. It is saved as its byte-exact Latin-1 text.
    @Test
    fun staticRecordBytesHoldsABytesFieldWithinTheBoundItsSchemaDeclares() {
        val sm = StaticRecordBytesStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_record_bytes"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The bytes an event's payload carries are read into a bytes variable, into a
    // record's field and into a whole record, each held to its own bound: a value
    // past it writes nothing, raises error.execution and ends its block. The wire
    // spells a byte string as its byte-exact Latin-1 text.
    @Test
    fun staticPayloadBytesReadsTheBytesAnEventCarriesWithinTheirBounds() {
        val sm = StaticPayloadBytesStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_payload_bytes"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A composed payload is read at depths 1 to 3, and a delivery outside its type at
    // any depth is refused whole, before any transition is selected, error.execution
    // raised once (docs/adr/0086, sections 4.2, 6 and 14.2).
    @Test
    fun staticComposedPayloadReadsAPayloadAtAnyDepthAndRefusesOneOutsideItsTypeWhole() {
        val sm = StaticComposedPayloadStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_composed_payload"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A list of a payload that may be absent is measured, indexed and walked where
    // a test proves it present, a loop inside a loop over it included: a list of
    // numbers, of texts and of records, and one each element of a list holds. An
    // absent list and an empty one are two values, and one past its bound is
    // refused whole (docs/adr/0055, section 3; docs/adr/0086, section 6).
    @Test
    fun staticOptionalListPayloadWalksAListThatMayBeAbsentWhereItIsProven() {
        val sm = StaticOptionalListPayloadStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_optional_list_payload"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A <content expr> that names a record carries it whole as the event's data, a
    // composed field included: a payload relayed by `_event.data` comes back as it
    // was sent, and a record variable that holds a list is read back field by field
    // (docs/adr/0086, section 5.2, as amended 2026-12-03).
    @Test
    fun staticComposedContentCarriesARecordWholeAsTheEventsData() {
        val sm = StaticComposedContentStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_composed_content"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A payload whose records and enum the statechart does not import is relayed
    // whole by `_event.data`: they are known through the imports of the schema that
    // holds them, and what comes back is what was sent (docs/adr/0086, section 1.8,
    // as amended 2026-12-03).
    @Test
    fun staticComposedRelayRelaysARecordASchemaImportsWithoutAnImportOfItsOwn() {
        val sm = StaticComposedRelayStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_composed_relay"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // A record's string field is held to the UTF-8 bytes its schema declares: an
    // assignment past the bound — from a literal, a string variable or a payload —
    // writes nothing, raises error.execution and ends its block, and a list of
    // such records holds copies with their text.
    @Test
    fun staticRecordStringHoldsAStringFieldWithinTheBoundItsSchemaDeclares() {
        val sm = StaticRecordStringStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_record_string"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // An event's payload carries an enum field, the variant's declared name: a
    // guard compares it to a variant and an assignment stores it in a variable of
    // the enum.
    @Test
    fun staticPayloadEnumReadsAVariantTheEventNames() {
        val sm = StaticPayloadEnumStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_payload_enum"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // An event's payload carries an enum field beside a list of records its
    // schema's second revision added: the field is a value of its enum there too,
    // compared to a variant and to a variable of the enum and stored in that
    // variable.
    @Test
    fun staticPayloadEnumGrownReadsTheVariantBesideAList() {
        val sm = StaticPayloadEnumGrownStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_payload_enum_grown"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The payload of the event a transition is on is carried on as the <param>s
    // of a <send>: an enum field as the name its enum declares and an integer,
    // read where the send runs.
    @Test
    fun staticPayloadRelayCarriesOnWhatItsEventCarried() {
        val sm = StaticPayloadRelayStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_payload_relay"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // One copy of a shared to-do list, as each of the three that took part in one
    // run of it was driven: a copy stamps a change with its clock, takes it in and
    // sends it whole to its group (`record_list.change` by `#people`), takes in each
    // peer's change whole as its delivery layer gives it, and each field of each to-do
    // keeps the values nobody has written over. Every step states what the copy sent
    // its peers.
    @Test
    fun todoPeerIsAlicesCopyOfASharedList() {
        replayTodoPeer(scenario("todo_peer_alice"))
    }

    @Test
    fun todoPeerIsBobsCopyOfASharedList() {
        replayTodoPeer(scenario("todo_peer_bob"))
    }

    @Test
    fun todoPeerIsCarolsCopyOfASharedList() {
        replayTodoPeer(scenario("todo_peer_carol"))
    }

    // A child session that talks to a Mesh peer is given a router of its own by the
    // factory the driver registers as the machine's host (SCE_MESH.md, Child
    // Sessions in Mesh): what it sends is recorded under its invoke and start, and a
    // step's `invoke` reaches it through that router, a grandchild's through the
    // router its parent's router answered for it.
    @Test
    fun staticChildMeshGivesEachChildARouterOfItsOwn() {
        val sends = RecordedSends()
        val children = ChildRouters(sends)
        val sm = StaticChildMeshStateMachine()
        sm.registerMeshRouter(sends.router)
        sm.registerChildMeshRouters(children.factory)
        sm.initialize()
        try {
            replay(
                scenario("static_child_mesh"),
                send = { event, data -> sm.sendEventByName(event, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                sent = { sends.take() },
                children = children,
            )
        } finally {
            sm.cleanup()
        }
    }

    /** One run of `todo_peer`, on a machine of its own whose sends to its peers are recorded. */
    private fun replayTodoPeer(scenario: JsonObject) {
        val sends = RecordedSends()
        val sm = TodoPeerStateMachine()
        sm.registerMeshRouter(sends.router)
        sm.initialize()
        try {
            replay(
                scenario,
                send = { event, data -> sm.sendEventByName(event, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                sent = { sends.take() },
            )
        } finally {
            sm.cleanup()
        }
    }

    // The standard shared record list (sce:std/shared/record_list.scxml), its scenarios'
    // machine named by its library name: a copy, which sends each change of its own
    // whole by `#people` and takes its peers' changes whole (docs/adr/0085).
    @Test
    fun recordListIsAPersonsCopyOfASharedList() {
        replayRecordList(scenario("record_list_person"))
    }

    // A change and the one it writes over, given in their causal order, the only order
    // the list's delivery layer gives (docs/adr/0085, section 9.3).
    @Test
    fun recordListTakesAChangeAfterTheOneItWritesOver() {
        replayRecordList(scenario("record_list_out_of_causal_order_is_not_given"))
    }

    // A standard record list a host started has no parent: it tells no one of the
    // registers its changes move, and nothing fails.
    @Test
    fun recordListStartedByAHostTellsNoParent() {
        replayRecordList(scenario("record_list_alone"))
    }

    // A copy given no Mesh router keeps every change it makes: what it does to itself is
    // queued before a send to a peer is refused where it is made (docs/adr/0046).
    @Test
    fun recordListHoldsItsChangesWithNoRouter() {
        replayRecordList(scenario("record_list_offline"))
    }

    // A change is one unit and one message: staged, stamped once, taken in whole, and
    // sent whole as `record_list.change`, which a peer takes in whole (docs/adr/0085).
    @Test
    fun recordListTakesAChangeAsOneUnit() {
        replayRecordList(scenario("record_list_change"))
    }

    // A field is emptied and a row retired by writing over what the copy has seen, and a
    // write it had not seen stays (docs/adr/0046).
    @Test
    fun recordListClearsAFieldAndRetiresARow() {
        replayRecordList(scenario("record_list_retire"))
    }

    // A copy that keeps a journal offers each change to its host and takes it in at the
    // verdict of its delivery layer, reporting the outcome (docs/adr/0083, docs/adr/0093).
    @Test
    fun recordListOffersEachChangeToItsJournal() {
        replayRecordList(scenario("record_list_journal"))
    }

    // A change taken in provisionally is confirmed or withdrawn by its undo record, the
    // suffix after it with it, latest first (docs/adr/0093, section 3.4).
    @Test
    fun recordListWithdrawsAProvisionalChangeByItsUndoRecord() {
        replayRecordList(scenario("record_list_provisional"))
    }

    // The host's word of the highest own stamp its layer holds raises the clock, and the
    // next stamp is after it (docs/adr/0093, section 4.3).
    @Test
    fun recordListIsRaisedToItsOwnHighestStamp() {
        replayRecordList(scenario("record_list_raise"))
    }

    // A copy built again is given back what was made, whole, and sends nothing while it
    // is (docs/adr/0083, section 1.5; docs/adr/0085, section 7.2).
    @Test
    fun recordListIsBuiltAgainByRecall() {
        replayRecordList(scenario("record_list_recall"))
    }

    // A stable state is handed over, then the changes after its cut (docs/adr/0085,
    // section 4.4).
    @Test
    fun recordListIsBuiltAgainFromAStableState() {
        replayRecordList(scenario("record_list_restore"))
    }

    /**
     * One run of `record_list`, on a machine of its own whose sends to its peers are
     * recorded, or, for a scenario that gives it no router, that is given none.
     */
    private fun replayRecordList(scenario: JsonObject) {
        val sends = RecordedSends()
        val sm = RecordListStateMachine()
        val routed = routed(scenario)
        if (routed) {
            sm.registerMeshRouter(sends.router)
        }
        val sent: (() -> List<JsonElement>)? = if (routed) {
            { sends.take() }
        } else {
            null
        }
        sm.initialize()
        try {
            replay(
                scenario,
                send = { event, data -> sm.sendEventByName(event, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                sent = sent,
            )
        } finally {
            sm.cleanup()
        }
    }

    // A statechart that invokes the standard record list by its library name is told
    // what each register a change moved holds: its count and its values in the order of
    // their dots, a count of 0 when every value was written over, and nothing for a
    // write the list already held. The machine needs `tick`: the list takes a write in
    // one round and what it tells reaches the parent in the next.
    @Test
    fun recordListParentIsToldWhatEachRegisterHolds() {
        replayRecordListParent(scenario("record_list_parent"))
    }

    // Two changes that clear one value at once, given in both orders, leave the value
    // gone with nothing held, and the parent is told each register a change moved once
    // (docs/adr/0085, section 9.3).
    @Test
    fun recordListTakesTwoConcurrentClearsInEitherOrder() {
        replayRecordListParent(scenario("record_list_concurrent_clears"))
    }

    // A statechart that invokes a list that keeps a journal is told each change's
    // verdict: its registers once it is accepted or held, `peerRefused` once when it is
    // refused, and a provisional change as pending, then confirmed or withdrawn
    // (docs/adr/0093, section 3.3).
    @Test
    fun recordListParentIsToldEachVerdict() {
        replayRecordListParent(scenario("record_list_verdict"))
    }

    /** One run of `record_list_parent`, which invokes the list as its child. */
    private fun replayRecordListParent(scenario: JsonObject) {
        val sm = RecordListParentStateMachine()
        sm.initialize()
        try {
            replay(
                scenario,
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { repeat(SETTLE_TICKS) { sm.tick() } },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }

    // One copy of the list of who is online, as each of the three that took part in
    // one afternoon of it was driven: a client says it is here to the hub, the hub
    // keeps what it was told for a ttl and tells every copy on one topic, and an
    // entry is let go by the machine's own delayed send. The machine runs on a
    // manual clock, which the scenario's `advance_ms` steps move on, and every step
    // states what the copy sent its peers.
    @Test
    fun presencePeerIsAlicesCopyOfWhoIsOnline() {
        replayPresencePeer(scenario("presence_peer_alice"))
    }

    @Test
    fun presencePeerIsBobsCopyOfWhoIsOnline() {
        replayPresencePeer(scenario("presence_peer_bob"))
    }

    @Test
    fun presencePeerIsTheHubTheCopiesOfWhoIsOnlineSendTo() {
        replayPresencePeer(scenario("presence_peer_server"))
    }

    /** One run of `presence_peer`, on a manual clock, with its sends to its peers recorded. */
    private fun replayPresencePeer(scenario: JsonObject) {
        val sends = RecordedSends()
        val sm = PresencePeerStateMachine()
        sm.clock = ManualClock(0)
        sm.registerMeshRouter(sends.router)
        sm.initialize()
        try {
            replay(
                scenario,
                send = { event, data -> sm.sendEventByName(event, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                advanceUs = { us -> sm.advanceTimeUs(us) },
                sent = { sends.take() },
            )
        } finally {
            sm.cleanup()
        }
    }

    // One copy of a shared sheet, as each of the three that took part in one run
    // of it was driven: its cells merge as the to-do list's fields do, and its
    // rows and columns are sequences every copy orders alike, with what was
    // removed kept apart from what was placed. Every step states what the copy
    // sent its peers.
    @Test
    fun sheetPeerIsAlicesCopyOfASharedSheet() {
        replaySheetPeer(scenario("sheet_peer_alice"))
    }

    @Test
    fun sheetPeerIsBobsCopyOfASharedSheet() {
        replaySheetPeer(scenario("sheet_peer_bob"))
    }

    @Test
    fun sheetPeerIsTheHubTheCopiesOfASharedSheetSendTo() {
        replaySheetPeer(scenario("sheet_peer_server"))
    }

    /** One run of `sheet_peer`, on a machine of its own whose sends to its peers are recorded. */
    private fun replaySheetPeer(scenario: JsonObject) {
        val sends = RecordedSends()
        val sm = SheetPeerStateMachine()
        sm.registerMeshRouter(sends.router)
        sm.initialize()
        try {
            replay(
                scenario,
                send = { event, data -> sm.sendEventByName(event, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
                sent = { sends.take() },
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun staticPayloadReadsTheFieldsOfItsEvent() {
        val sm = StaticPayloadStateMachine()
        sm.initialize()
        try {
            replay(
                scenario("static_payload"),
                send = { name, data -> sm.sendEventByName(name, EventMetadata(data = data)) },
                tick = { sm.tick() },
                save = { sm.save() },
                ended = { sm.isInFinalState },
            )
        } finally {
            sm.cleanup()
        }
    }
}
