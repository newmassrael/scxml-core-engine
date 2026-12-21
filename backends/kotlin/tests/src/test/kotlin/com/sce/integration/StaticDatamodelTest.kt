// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// datamodel="sce-static" (docs/SCE_ACCEPTED_SUBSET.md §2.15) — Kotlin
// compile+run gate.
//
// The committed SMs (com/sce/integration/static_datamodel/<machine>/<machine>Sm.kt) are
// generated from sce-build/tests/fixtures/static_datamodel/<machine>.scxml
// (regen: scripts/materialize.sh kotlin-static-datamodel). Their variables are
// Kotlin fields and every expression — the guard reading `count` and `In()`,
// the `<assign>`s, the `<if>` / `<elseif>` pair, a record's field updates —
// was lowered to native Kotlin, so each machine is constructed with NO script
// engine and its datamodel is read straight off the fields.

package com.sce.integration

import com.sce.integration.static_datamodel.static_bytes.StaticBytesStateMachine
import com.sce.integration.static_datamodel.static_counter.StaticCounterEvent
import com.sce.integration.static_datamodel.static_counter.StaticCounterState
import com.sce.integration.static_datamodel.static_counter.StaticCounterStateMachine
import com.sce.integration.static_datamodel.static_enum.StaticEnumEvent
import com.sce.integration.static_datamodel.static_enum.StaticEnumStateMachine
import com.sce.integration.static_datamodel.static_enum.StaticEnumViewModeEnum
import com.sce.integration.static_datamodel.static_host_call.RecordingStaticHostCallActions
import com.sce.integration.static_datamodel.static_host_call.StaticHostCallEvent
import com.sce.integration.static_datamodel.static_host_call.StaticHostCallState
import com.sce.integration.static_datamodel.static_host_call.StaticHostCallActions
import com.sce.integration.static_datamodel.static_host_call.StaticHostCallStateMachine
import com.sce.integration.static_datamodel.static_host_duty.RecordingStaticHostDutyActions
import com.sce.integration.static_datamodel.static_host_duty.StaticHostDutyActions
import com.sce.integration.static_datamodel.static_host_duty.StaticHostDutyEvent
import com.sce.integration.static_datamodel.static_host_duty.StaticHostDutyState
import com.sce.integration.static_datamodel.static_host_duty.StaticHostDutyStateMachine
import com.sce.integration.static_datamodel.static_history.StaticHistoryEvent
import com.sce.integration.static_datamodel.static_history.StaticHistoryState
import com.sce.integration.static_datamodel.static_history.StaticHistoryStateMachine
import com.sce.integration.static_datamodel.static_invoke_tree.StaticInvokeTreeStateMachine
import com.sce.integration.static_datamodel.static_list.StaticListEvent
import com.sce.integration.static_datamodel.static_list.StaticListStateMachine
import com.sce.integration.static_datamodel.static_optional.StaticOptionalDueRecord
import com.sce.integration.static_datamodel.static_optional.StaticOptionalStateMachine
import com.sce.integration.static_datamodel.static_optional.StaticOptionalStatusEnum
import com.sce.integration.static_datamodel.static_optional_record.StaticOptionalRecordItemRecord
import com.sce.integration.static_datamodel.static_optional_record.StaticOptionalRecordStateMachine
import com.sce.integration.static_datamodel.static_optional_unwidened.StaticOptionalUnwidenedStateMachine
import com.sce.integration.static_datamodel.static_overflow.StaticOverflowEvent
import com.sce.integration.static_datamodel.static_overflow.StaticOverflowState
import com.sce.integration.static_datamodel.static_overflow.StaticOverflowStateMachine
import com.sce.integration.static_datamodel.static_payload_bytes.StaticPayloadBytesStateMachine
import com.sce.integration.static_datamodel.static_record.StaticRecordDayRecord
import com.sce.integration.static_datamodel.static_record.StaticRecordEvent
import com.sce.integration.static_datamodel.static_record.StaticRecordStateMachine
import com.sce.integration.static_datamodel.static_record_bytes.StaticRecordBytesEvent
import com.sce.integration.static_datamodel.static_record_bytes.StaticRecordBytesStateMachine
import com.sce.integration.static_datamodel.static_record_string.StaticRecordStringStateMachine
import com.sce.integration.static_datamodel.static_schema_pending.StaticSchemaPendingStateMachine
import com.sce.integration.static_datamodel.static_schema_revision.StaticSchemaRevisionStateMachine
import com.sce.integration.static_datamodel.static_string_capacity.StaticStringCapacityStateMachine
import com.sce.integration.static_datamodel.static_timers.StaticTimersEvent
import com.sce.integration.static_datamodel.static_timers.StaticTimersStateMachine
import com.sce.runtime.ActionRealization
import com.sce.runtime.EventMetadata
import com.sce.runtime.Json
import com.sce.runtime.ManualClock
import com.sce.runtime.RunTrace
import com.sce.runtime.SavedState
import com.sce.runtime.StateRefusal
import java.io.File
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.DisplayName
import org.junit.jupiter.api.Test

/// W3C SCXML 5.2 / 5.4 under SCE's statically typed data model.
@DisplayName("StaticDatamodel — sce-static variables as native fields, no script engine (Kotlin AOT)")
class StaticDatamodelTest {

    private fun ticks(sm: StaticCounterStateMachine, n: Int) {
        repeat(n) {
            sm.send(StaticCounterEvent.Tick)
            sm.tick()
        }
    }

    @Test
    fun theVariablesStartAtTheirDeclaredValues() {
        // No script-engine argument: the model is engine-free by definition.
        val sm = StaticCounterStateMachine()
        sm.initialize()
        try {
            assertEquals(StaticCounterState.Counting, sm.currentState.value)
            assertEquals(0u, sm.count, "count is declared expr=\"0\"")
            assertEquals(false, sm.ready, "ready is declared expr=\"false\"")
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun anAssignmentAndAConditionalReadTheFields() {
        val sm = StaticCounterStateMachine()
        sm.initialize()
        try {
            ticks(sm, 5)
            assertEquals(5u, sm.count, "each tick assigns count + 1")
            assertEquals(true, sm.ready, "the <if cond=\"count === 5\"> branch ran")

            ticks(sm, 3)
            assertEquals(8u, sm.count)
            assertEquals(false, sm.ready, "the <elseif cond=\"count > 7\"> branch ran")
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun theGuardStopsTheCounterAtItsBound() {
        // `count < 10 && In('counting')`: the eleventh tick finds the guard
        // false, so no transition is taken and count stays where it was.
        val sm = StaticCounterStateMachine()
        sm.initialize()
        try {
            ticks(sm, 11)
            assertEquals(10u, sm.count, "the guard holds count at 10")
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aGuardReadingABoolFieldTakesItsTransition() {
        val sm = StaticCounterStateMachine()
        sm.initialize()
        try {
            sm.send(StaticCounterEvent.Go)
            sm.tick()
            assertEquals(
                StaticCounterState.Counting,
                sm.currentState.value,
                "ready is false, so `go` is not taken"
            )

            ticks(sm, 5)
            sm.send(StaticCounterEvent.Go)
            sm.tick()
            assertEquals(StaticCounterState.Done, sm.terminalState, "ready is true after five ticks")
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun theSnapshotIsPublishedAtEachMacrostepBoundary() {
        val sm = StaticCounterStateMachine()
        sm.initialize()
        try {
            // The first macrostep settles inside initialize().
            val first = sm.snapshot.value
            assertEquals(setOf(StaticCounterState.Counting), first.configuration)
            assertEquals(StaticCounterStateMachine.Data(count = 0u, ready = false), first.data)
            assertEquals(false, first.truncated)

            ticks(sm, 5)
            assertEquals(
                StaticCounterStateMachine.Data(count = 5u, ready = true),
                sm.snapshot.value.data,
                "the snapshot carries the datamodel as the macrostep left it"
            )

            sm.send(StaticCounterEvent.Go)
            sm.tick()
            assertEquals(
                setOf(StaticCounterState.Done),
                sm.snapshot.value.configuration,
                "reaching a top-level final state is a macrostep boundary too"
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aPublishedSnapshotDoesNotChangeAfterwards() {
        // Immutable by construction: a host holding an earlier snapshot keeps
        // what it saw, whatever the machine does next.
        val sm = StaticCounterStateMachine()
        sm.initialize()
        try {
            val before = sm.snapshot.value
            ticks(sm, 3)
            assertEquals(StaticCounterStateMachine.Data(count = 0u, ready = false), before.data)
            assertEquals(setOf(StaticCounterState.Counting), before.configuration)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aHostActionTakesTypedDatamodelArgumentsWithNoEventInScope() {
        // `<sce:action name="showAttempts">` in `<onentry>`, its arguments a
        // variable and a comparison over it. Under any other data model an
        // eventless action takes no arguments; here each is a typed
        // expression, and the host method's parameter types are theirs.
        // The generated recording host: no hand-written stand-in, and its
        // calls cannot drift from the interface they record.
        val host = RecordingStaticHostCallActions()
        val sm = StaticHostCallStateMachine(host)
        sm.initialize()
        try {
            repeat(4) {
                sm.send(StaticHostCallEvent.Retry)
                sm.tick()
            }
            assertEquals(
                listOf(
                    RecordingStaticHostCallActions.Call.ShowAttempts(0u, false),
                    RecordingStaticHostCallActions.Call.ShowAttempts(1u, false),
                    RecordingStaticHostCallActions.Call.ShowAttempts(2u, false),
                    RecordingStaticHostCallActions.Call.ShowAttempts(3u, true),
                ),
                host.calls,
                "one call per entry of `idle`, each with the datamodel as it stood; " +
                    "the fourth retry finds `attempts < 3` false and re-enters nothing"
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aHostActionTakesAnArgumentThatMayBeAbsentAsANullable() {
        // `showDue(day, urgent)` takes `due`, an `optional<int32>`, and `urgent`, an
        // `optional<bool>` (docs/adr/0055, step 10): the interface's parameters are
        // `Int?` and `Boolean?`, so the recording host holds a value as itself and an
        // absent one as `null`, and a present `false` is not `null`.
        val host = RecordingStaticHostCallActions()
        val sm = StaticHostCallStateMachine(host)
        sm.initialize()
        try {
            for (event in listOf(StaticHostCallEvent.Plan, StaticHostCallEvent.Escalate, StaticHostCallEvent.Unplan)) {
                sm.send(event)
                sm.tick()
            }
            assertEquals(
                listOf(
                    RecordingStaticHostCallActions.Call.ShowDue(7, null),
                    RecordingStaticHostCallActions.Call.ShowDue(7, true),
                    RecordingStaticHostCallActions.Call.ShowDue(null, false),
                ),
                host.calls.drop(1),
                "after the call `idle`'s entry made: `plan` gives `due` a day and leaves `urgent` " +
                    "absent, `escalate` gives `urgent` a value, and `unplan` makes `due` absent and " +
                    "`urgent` false"
            )
        } finally {
            sm.cleanup()
        }
    }

    /**
     * docs/adr/0156, D17: each step of a traced run of `static_host_call` says the
     * variables it left, in the form a saved state writes them, an absent optional
     * as `null`, and the calls of the host it made, each act by its name with its
     * arguments in that form, told once and of the step that made it; every call
     * still reaches the host, and a cleared port gives the machine its host back.
     * The twin of the Rust lane's
     * `the_trace_port_says_the_datamodel_and_the_calls_of_each_step`, the C11
     * lane's `c11_integration_traced_static_run` and the Go lane's
     * `TestATracedStaticRunSaysItsData`, on the same document and events. Turns red
     * if a step says no datamodel or another form of it, a call is told twice, of
     * another step or not at all, an argument is told in another form, or the host
     * the machine calls in place of its own does not hand a call on.
     */
    @Test
    fun aTracedStaticRunSaysItsData() {
        val host = RecordingStaticHostCallActions()
        val sm = StaticHostCallStateMachine(host)
        val trace = RunTrace()
        sm.tracePort = trace::push
        sm.initialize()
        try {
            for (event in listOf(StaticHostCallEvent.Plan, StaticHostCallEvent.Retry)) {
                sm.send(event)
                sm.tick()
            }
            val want = listOf(
                """{"kind": "start", "entered": ["idle"], "configuration": ["idle"], """ +
                    """"datamodel": {"attempts":0,"due":null,"urgent":null}, """ +
                    """"called": [{"name": "showAttempts", "arguments": {"count":0,"exhausted":false}}]}""",
                """{"kind": "external", "event": "plan", "data": null, "fired": [{"source": "idle", "index": 1}], """ +
                    """"exited": [], "entered": [], "configuration": ["idle"], """ +
                    """"datamodel": {"attempts":0,"due":7,"urgent":null}, """ +
                    """"called": [{"name": "showDue", "arguments": {"day":7,"urgent":null}}]}""",
                """{"kind": "external", "event": "retry", "data": null, "fired": [{"source": "idle", "index": 0}], """ +
                    """"exited": ["idle"], "entered": ["idle"], "configuration": ["idle"], """ +
                    """"datamodel": {"attempts":1,"due":7,"urgent":null}, """ +
                    """"called": [{"name": "showAttempts", "arguments": {"count":1,"exhausted":false}}]}""",
            )
            assertEquals(want, trace.steps.map { it.toJson() }, "the steps the trace port was told")
            val handed = listOf(
                RecordingStaticHostCallActions.Call.ShowAttempts(0u, false),
                RecordingStaticHostCallActions.Call.ShowDue(7, null),
                RecordingStaticHostCallActions.Call.ShowAttempts(1u, false),
            )
            assertEquals(handed, host.calls, "the host is handed every call the machine made")

            // A cleared port gives the machine its host back: the host is still
            // handed each call, and no step is told.
            sm.tracePort = null
            sm.send(StaticHostCallEvent.Escalate)
            sm.tick()
            assertEquals(want.size, trace.steps.size, "a cleared port is told no step")
            assertEquals(
                handed + RecordingStaticHostCallActions.Call.ShowDue(7, true),
                host.calls,
                "with the port cleared the host is handed each call",
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aMachineThatPublishesNoVariableSnapshotsItsConfigurationAlone() {
        // `attempts` is not declared sce:direction="out", so it is the
        // machine's own: the snapshot carries no `Data`, only where the
        // machine is.
        val sm = StaticHostCallStateMachine(RecordingStaticHostCallActions())
        sm.initialize()
        try {
            assertEquals(setOf(StaticHostCallState.Idle), sm.snapshot.value.configuration)
            assertEquals(false, sm.snapshot.value.truncated)
        } finally {
            sm.cleanup()
        }
    }

    // ── static_host_duty: what a host says it does with the machine's duties ──
    // (docs/adr/0038, decision 3)

    /** A host that states it performs the duties, and keeps the names of the calls it was given. */
    private class PerformingHostDutyActions : StaticHostDutyActions {
        override val realization: ActionRealization = ActionRealization.PERFORMS
        val calls = mutableListOf<String>()

        override fun startKeepalive() {
            calls += "start_keepalive"
        }

        override fun noteEngaged() {
            calls += "note_engaged"
        }

        override fun stopKeepalive() {
            calls += "stop_keepalive"
        }
    }

    /** A host that states, by hand, that it only simulates the duties. */
    private class SimulatingHostDutyActions : StaticHostDutyActions {
        override val realization: ActionRealization = ActionRealization.SIMULATES

        override fun startKeepalive() {}

        override fun noteEngaged() {}

        override fun stopKeepalive() {}
    }

    @Test
    fun aHostThatPerformsTheDutiesIsAcceptedAndCalled() {
        val host = PerformingHostDutyActions()
        val sm = StaticHostDutyStateMachine(host)
        sm.initialize()
        try {
            assertEquals(StaticHostDutyState.Idle, sm.currentState.value)
            sm.send(StaticHostDutyEvent.Engage)
            sm.tick()
            sm.send(StaticHostDutyEvent.Release)
            sm.tick()
            assertEquals(
                listOf("start_keepalive", "note_engaged", "stop_keepalive"),
                host.calls,
                "the duty is taken and the notice given on entering `engaged`, the duty given back on leaving it"
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aHostThatSimulatesTheDutiesIsRefusedAtConstruction() {
        val refusal =
            assertThrows(IllegalArgumentException::class.java) {
                StaticHostDutyStateMachine(SimulatingHostDutyActions())
            }
        val message = refusal.message ?: ""
        assertTrue(message.contains("StaticHostDuty"), "the message names the machine: $message")
        assertTrue(message.contains("only simulates"), "the message says the host only simulates: $message")
        assertTrue(message.contains("acceptSimulatedHost"), "the message names the opt-in: $message")
    }

    @Test
    fun theGeneratedRecordingHostSimulatesSoItIsRefusedWithoutTheOptIn() {
        assertEquals(ActionRealization.SIMULATES, RecordingStaticHostDutyActions().realization)
        assertThrows(IllegalArgumentException::class.java) {
            StaticHostDutyStateMachine(RecordingStaticHostDutyActions())
        }
    }

    @Test
    fun theOptInAcceptsAHostThatSimulatesTheDuties() {
        val host = RecordingStaticHostDutyActions()
        val sm = StaticHostDutyStateMachine(host, acceptSimulatedHost = true)
        sm.initialize()
        try {
            sm.send(StaticHostDutyEvent.Engage)
            sm.tick()
            assertEquals(
                listOf(
                    RecordingStaticHostDutyActions.Call.StartKeepalive,
                    RecordingStaticHostDutyActions.Call.NoteEngaged,
                ),
                host.calls,
                "a host accepted on purpose is called like any other"
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aMachineWithNoDutyTakesAHostThatDeclaresNoRealization() {
        // `static_host_call` states no duty, so its interface has no `realization`
        // and a host written without one compiles and is built without the opt-in.
        val seen = mutableListOf<Pair<UInt, Boolean>>()
        val host =
            object : StaticHostCallActions {
                override fun showAttempts(count: UInt, exhausted: Boolean) {
                    seen += count to exhausted
                }

                override fun showDue(day: Int?, urgent: Boolean?) = Unit
            }
        val sm = StaticHostCallStateMachine(host)
        sm.initialize()
        try {
            assertEquals(listOf(0u to false), seen, "entering `idle` shows the first attempt")
        } finally {
            sm.cleanup()
        }
    }

    // ── static_record: a record variable, built whole, updated field by field ──

    private fun day(year: Int, month: Int, dayOfMonth: Int) =
        StaticRecordDayRecord(year.toUShort(), month.toUByte(), dayOfMonth.toUByte())

    @Test
    fun aRecordVariableStartsAsItsSetsBuiltIt() {
        val sm = StaticRecordStateMachine()
        sm.initialize()
        try {
            assertEquals(day(2026, 9, 24), sm.shown, "one <sce:set> per field of Day")
            assertEquals(
                StaticRecordStateMachine.Data(shown = day(2026, 9, 24), refusals = 0u),
                sm.snapshot.value.data,
                "the snapshot carries the record as one value"
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aFieldIsUpdatedAloneAndAGuardReadsIt() {
        // `shown.dayOfMonth < DaysInMonth(shown.year, shown.month)` guards
        // `shown.dayOfMonth + 1`, the bound computed by the imported
        // algorithm: September has 30 days, so six steps from the 24th reach
        // 30 and the seventh finds the guard false. The other fields are
        // carried over untouched by each update.
        val sm = StaticRecordStateMachine()
        sm.initialize()
        try {
            repeat(7) {
                sm.send(StaticRecordEvent.Next)
                sm.tick()
            }
            assertEquals(day(2026, 9, 30), sm.shown)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun theImportedAlgorithmBoundsTheStepByTheMonthItIsIn() {
        // The same guard in February: 28 days in 2027, 29 in the leap year
        // 2028 — the algorithm is called with the record's fields each time,
        // not folded to a constant.
        val sm = StaticRecordStateMachine()
        sm.initialize()
        try {
            sm.raiseDayPicked(2027.toUShort(), 2.toUByte(), 27.toUByte())
            sm.tick()
            repeat(3) {
                sm.send(StaticRecordEvent.Next)
                sm.tick()
            }
            assertEquals(day(2027, 2, 28), sm.shown)

            sm.raiseDayPicked(2028.toUShort(), 2.toUByte(), 27.toUByte())
            sm.tick()
            repeat(3) {
                sm.send(StaticRecordEvent.Next)
                sm.tick()
            }
            assertEquals(day(2028, 2, 29), sm.shown)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aTypedPayloadReplacesTheRecordFieldByField() {
        val sm = StaticRecordStateMachine()
        sm.initialize()
        try {
            sm.raiseDayPicked(2027.toUShort(), 1.toUByte(), 3.toUByte())
            sm.tick()
            assertEquals(day(2027, 1, 3), sm.shown)
            assertEquals(day(2027, 1, 3), sm.snapshot.value.data.shown)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aDeliveryWithoutThePayloadRunsNoneOfTheContent() {
        // W3C SCXML 3.12.2 / 4.9: the content reads a payload this delivery
        // did not carry — an execution error, which stops the block before
        // any of it runs and goes on the internal queue for the document to
        // answer.
        val sm = StaticRecordStateMachine()
        sm.initialize()
        try {
            sm.send(StaticRecordEvent.Day.Picked)
            sm.tick()
            assertEquals(day(2026, 9, 24), sm.shown, "no field was assigned")
            assertEquals(1u, sm.refusals, "error.execution reached the document once")
        } finally {
            sm.cleanup()
        }
    }

    // ── static_list: a list variable, appended to, cleared, held to its bound ──

    private fun pick(sm: StaticListStateMachine, dayOfMonth: Int) {
        sm.raiseDayPicked(2026.toUShort(), 9.toUByte(), dayOfMonth.toUByte())
        sm.tick()
    }

    @Test
    fun aListStartsEmptyAndTakesEachAppendInOrder() {
        val sm = StaticListStateMachine()
        sm.initialize()
        try {
            assertEquals(emptyList<UByte>(), sm.picked)
            pick(sm, 3)
            pick(sm, 1)
            assertEquals(listOf(3.toUByte(), 1.toUByte()), sm.picked)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aListIsMeasuredByLenInAnAssignmentAndInAGuard() {
        // `count` is assigned len(picked) after each append, and `full` is
        // taken only while len(picked) === 3.
        val sm = StaticListStateMachine()
        sm.initialize()
        try {
            pick(sm, 4)
            pick(sm, 5)
            assertEquals(2u, sm.count)
            sm.send(StaticListEvent.Full)
            sm.tick()
            assertEquals(
                setOf(com.sce.integration.static_datamodel.static_list.StaticListState.Collecting),
                sm.snapshot.value.configuration,
                "two of three picked: the guard holds `full` back"
            )
            pick(sm, 6)
            assertEquals(3u, sm.count)
            sm.send(StaticListEvent.Full)
            sm.tick()
            assertEquals(
                setOf(com.sce.integration.static_datamodel.static_list.StaticListState.Done),
                sm.snapshot.value.configuration
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun anAppendPastTheCapacityAppendsNothingAndIsAnExecutionError() {
        // sce:capacity="3" is kept on every backend: the fourth pick finds
        // the list full, leaves it as it was, and says so with
        // error.execution (W3C SCXML 3.12.2) rather than growing.
        val sm = StaticListStateMachine()
        sm.initialize()
        try {
            listOf(5, 6, 7, 8).forEach { pick(sm, it) }
            assertEquals(listOf(5.toUByte(), 6.toUByte(), 7.toUByte()), sm.picked)
            assertEquals(1u, sm.refusals)
        } finally {
            sm.cleanup()
        }
    }

    // ── static_overflow: an integer operation that overflows is received ──

    private fun overflowSend(sm: StaticOverflowStateMachine, event: StaticOverflowEvent) {
        sm.send(event)
        sm.tick()
    }

    @Test
    fun anAssignmentThatOverflowsIsSkippedAndIsAnExecutionError() {
        // `level + 3` from 253 would be 256, which a uint8 cannot hold: the
        // assignment does not happen — no wrap to 0 — and error.execution
        // says so (SCE_FORGE.md §3.4.1, E12 D5).
        val sm = StaticOverflowStateMachine()
        sm.initialize()
        try {
            overflowSend(sm, StaticOverflowEvent.Up)
            assertEquals(253.toUByte(), sm.level)
            assertEquals(0u, sm.refusals)
            overflowSend(sm, StaticOverflowEvent.Up)
            assertEquals(253.toUByte(), sm.level, "the overflowing assignment wrote nothing")
            assertEquals(1u, sm.refusals, "error.execution reached the document once")
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aConditionThatOverflowsIsFalseAndIsAnExecutionError() {
        // W3C SCXML 5.9: a condition that cannot be evaluated is false, and
        // error.execution says why — `level + 10` overflows at 253.
        val sm = StaticOverflowStateMachine()
        sm.initialize()
        try {
            overflowSend(sm, StaticOverflowEvent.Up)
            overflowSend(sm, StaticOverflowEvent.Probe)
            assertEquals(setOf(StaticOverflowState.Waiting), sm.snapshot.value.configuration)
            assertEquals(1u, sm.refusals)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aSumIsCheckedAtItsOperandsWidthNotAtTheComparisons() {
        // `level + 10` is a uint8 operation, so from 250 the sum is 260 —
        // past what it can hold — and the guard fails even though 260 > 0
        // would hold in a wider type: one rule for every place an integer is
        // computed (SCE_FORGE.md §3.4.1).
        val sm = StaticOverflowStateMachine()
        sm.initialize()
        try {
            overflowSend(sm, StaticOverflowEvent.Probe)
            assertEquals(setOf(StaticOverflowState.Waiting), sm.snapshot.value.configuration)
            assertEquals(1u, sm.refusals)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aClearEmptiesTheListAndAPublishedSnapshotKeepsWhatItSaw() {
        val sm = StaticListStateMachine()
        sm.initialize()
        try {
            pick(sm, 9)
            val before = sm.snapshot.value
            sm.send(StaticListEvent.Reset)
            sm.tick()
            assertEquals(emptyList<UByte>(), sm.picked)
            assertEquals(emptyList<UByte>(), sm.snapshot.value.data.picked)
            assertEquals(
                listOf(9.toUByte()),
                before.data.picked,
                "the list is immutable, so the earlier snapshot is unchanged"
            )
        } finally {
            sm.cleanup()
        }
    }

    // ── saving a machine and restoring it into a new process (E17) ──────────
    //
    // Each saved state goes through its JSON text and back before it is
    // restored, as one that crossed a process boundary would.

    private fun throughJson(saved: SavedState): SavedState = SavedState.fromJson(saved.toJson())

    /**
     * The saved state the shared fixture holds — the text every backend must
     * save after the same run and must restore from, which is what makes a
     * state saved by one backend a state another can read. Format 2, a tree of
     * sessions, whose root is the machine the test gives [ROOT] as its id
     * (docs/adr/0045): the text one backend saves is every backend's.
     */
    private fun sharedFixture(machine: String): String =
        File(repoRoot(), "sce-build/tests/fixtures/static_datamodel/saved/$machine.json").readText().trim()

    /**
     * The instance of [machine] as format 1 wrote it, which every backend still
     * restores: it holds no session id, and a child it lists is started again.
     */
    private fun format1Fixture(machine: String): String =
        File(repoRoot(), "sce-build/tests/fixtures/static_datamodel/saved/format1/$machine.json").readText().trim()

    /** The id the shared fixtures give their root. */
    private val ROOT = "fixture-root"

    // Found by walking up rather than by a fixed depth, because Gradle's
    // working directory is the project's and that is a build detail.
    private fun repoRoot(): File =
        generateSequence(File(System.getProperty("user.dir")).absoluteFile) { it.parentFile }
            .firstOrNull { File(it, "sce-build").isDirectory }
            ?: error("no ancestor of ${System.getProperty("user.dir")} holds sce-build/")

    @Test
    fun theSavedStateSchemaFileDeclaresTheStatusThisRuntimeDoes() {
        for (file in listOf(
            "schemas/sce-saved-state.v1.schema.json",
            "schemas/sce-saved-state.v2.schema.json",
            "schemas/sce-saved-state.v3.schema.json",
            "schemas/sce-saved-state.v4.schema.json",
            "schemas/sce-saved-state.v5.schema.json"
        )) {
            val schema = com.sce.runtime.Json.parse(File(repoRoot(), file).readText()) as Map<*, *>
            assertEquals(
                SavedState.SCHEMA_STATUS,
                schema["x-sce-schema-status"],
                "SCHEMA_STATUS and every format's schema header move together ($file, SCE_WIRE_CONTRACTS.md)"
            )
        }
    }

    /**
     * A format-2 reading fixture, restored at the moment the shared fixtures were
     * saved at by a machine of its document and saved at once: the text this
     * runtime writes for it.
     */
    private fun restoredAndSaved(name: String, saved: SavedState): String = when {
        name.startsWith("static_invoke_tree_working") -> {
            val sm = StaticInvokeTreeStateMachine()
            try {
                sm.clock = ManualClock(0)
                sm.restore(saved, savedAtMs)
                sm.save(savedAtMs).toJson()
            } finally {
                sm.cleanup()
            }
        }
        name.startsWith("static_timers") -> {
            val sm = StaticTimersStateMachine()
            try {
                sm.clock = ManualClock(0)
                sm.restore(saved, savedAtMs)
                sm.save(savedAtMs).toJson()
            } finally {
                sm.cleanup()
            }
        }
        else -> error("no machine of this suite restores the reading fixture $name")
    }

    @Test
    fun aFormat2TextIsReadAsTheFormat3TextOfTheSameName() {
        // docs/adr/0090, section 7: each origin a format-2 text stored is read by
        // the table, and the state is written back as format 4, whether a machine
        // restored it or not. Every text of `saved/format2/` is read here.
        val dir = File(repoRoot(), "sce-build/tests/fixtures/static_datamodel/saved/format2")
        val names = dir.listFiles().orEmpty()
            .filter { it.isFile && it.name.endsWith(".json") }
            .map { it.name }
            .sorted()
        assertTrue(names.isNotEmpty(), "the format-2 reading fixtures are in $dir")
        for (name in names) {
            val text = File(dir, name).readText().trim()
            val readAs = File(dir, "read_as/$name").readText().trim()
            val saved = SavedState.fromJson(text)
            assertEquals(readAs, saved.toJson(), "$name, read and written again, is read_as/$name")
            assertEquals(readAs, restoredAndSaved(name, saved), "$name, restored and saved, is read_as/$name")
        }
    }

    @Test
    fun aFormat4TextIsReadAsTheSharedTextWithNoIncarnation() {
        // docs/adr/0150, D6: a root saved before format 5 held no incarnation, so
        // it is read and restored with none, the identity it was started under,
        // and written again as format 5 without one, whether a machine restored
        // it or not. Every text of `saved/format4/` is read here.
        val dir = File(repoRoot(), "sce-build/tests/fixtures/static_datamodel/saved/format4")
        val names = dir.listFiles().orEmpty()
            .filter { it.isFile && it.name.endsWith(".json") }
            .map { it.name }
            .sorted()
        assertTrue(names.isNotEmpty(), "the format-4 reading fixtures are in $dir")
        for (name in names) {
            val text = File(dir, name).readText().trim()
            val readAs = File(dir, "read_as/$name").readText().trim()
            val saved = SavedState.fromJson(text)
            assertNull(saved.incarnation, "$name holds no incarnation")
            assertEquals(readAs, saved.toJson(), "$name, read and written again, is read_as/$name")
            assertEquals(readAs, restoredAndSaved(name, saved), "$name, restored and saved, is read_as/$name")
        }
    }

    @Test
    fun aRestoredMachineCarriesOnWhereTheSavedOneStood() {
        // Seven ticks: count 7, and `ready` set at 5 and not yet cleared.
        // `step` is the machine's own — saved though no snapshot publishes it.
        val sm = StaticCounterStateMachine()
        sm.initialize()
        val restored = StaticCounterStateMachine()
        try {
            ticks(sm, 7)
            restored.restore(throughJson(sm.save()))
            assertEquals(sm.snapshot.value, restored.snapshot.value)

            ticks(sm, 2)
            ticks(restored, 2)
            assertEquals(
                sm.snapshot.value,
                restored.snapshot.value,
                "both run on alike: count 9, and the <elseif> cleared ready"
            )
        } finally {
            sm.cleanup()
            restored.cleanup()
        }
    }

    @Test
    fun anEventSentAndNotYetDrivenThroughIsSavedWithTheMachine() {
        // The host sent `tick` and saved before ticking: the event is part of
        // the state — only the internal queue is empty at a macrostep boundary.
        val sm = StaticCounterStateMachine()
        sm.initialize()
        val restored = StaticCounterStateMachine()
        try {
            sm.send(StaticCounterEvent.Tick)
            val saved = throughJson(sm.save())
            assertEquals(1, saved.external.size, saved.toJson())
            restored.restore(saved)
            assertEquals(0u, restored.count, "not yet delivered")
            restored.tick()
            sm.tick()
            assertEquals(1u, restored.count, "delivered after the restore")
            assertEquals(sm.snapshot.value, restored.snapshot.value)
        } finally {
            sm.cleanup()
            restored.cleanup()
        }
    }

    @Test
    fun aMachineItsOwnCoroutineDrivesIsNotSaved() = runBlocking {
        // Its macrosteps run on another thread while a save would read it, and
        // its queued events sit in a channel: refused for the mode, which the
        // host chose, never for the moment.
        val sm = StaticCounterStateMachine()
        sm.start(this)
        try {
            withTimeout(10_000) { sm.snapshot.first { it.configuration.isNotEmpty() } }
            val refusal = assertThrows(StateRefusal::class.java) { sm.save() }
            assertTrue(refusal.message!!.contains("coroutine"), refusal.message)
        } finally {
            sm.stop()
        }
    }

    @Test
    fun aRestoreRunsNoOnentry() {
        // `idle`'s <onentry> calls the host. The saved run already made that
        // call; the restored machine must not make it again.
        val sm = StaticHostCallStateMachine(RecordingStaticHostCallActions())
        sm.initialize()
        val host = RecordingStaticHostCallActions()
        val restored = StaticHostCallStateMachine(host)
        try {
            sm.send(StaticHostCallEvent.Retry)
            sm.tick()
            restored.restore(throughJson(sm.save()))
            assertEquals(emptyList<Any>(), host.calls, "restoring entered nothing, so it called nothing")
            restored.send(StaticHostCallEvent.Retry)
            restored.tick()
            assertEquals(
                listOf(RecordingStaticHostCallActions.Call.ShowAttempts(2u, false)),
                host.calls,
                "the next entry sees the attempts the saved run had made"
            )
        } finally {
            sm.cleanup()
            restored.cleanup()
        }
    }

    @Test
    fun aRecordAndAListSaveTheTextEveryBackendSaves() {
        // The same runs the Rust suite makes, saving the shared fixture's text
        // byte for byte: keys are the document's ids, a record is an object of
        // its schema's fields, a list an array.
        val record = StaticRecordStateMachine(sessionId = ROOT, incarnation = FIXTURE_INCARNATION)
        record.initialize()
        val list = StaticListStateMachine(sessionId = ROOT, incarnation = FIXTURE_INCARNATION)
        list.initialize()
        try {
            record.raiseDayPicked(2027.toUShort(), 2.toUByte(), 27.toUByte())
            record.tick()
            assertEquals(sharedFixture("static_record"), record.save().toJson())

            pick(list, 4)
            pick(list, 2)
            assertEquals(sharedFixture("static_list"), list.save().toJson())
        } finally {
            record.cleanup()
            list.cleanup()
        }
    }

    @Test
    fun aStateAnotherBackendSavedIsRestored() {
        val record = StaticRecordStateMachine()
        val list = StaticListStateMachine()
        try {
            record.restore(SavedState.fromJson(sharedFixture("static_record")))
            assertEquals(day(2027, 2, 27), record.shown)

            list.restore(SavedState.fromJson(sharedFixture("static_list")))
            assertEquals(listOf(4.toUByte(), 2.toUByte()), list.picked)
            assertEquals(2u, list.count)
            pick(list, 6)
            assertEquals(3u, list.count, "the restored machine runs on from the saved values")
        } finally {
            record.cleanup()
            list.cleanup()
        }
    }

    // ── static_schema_revision: a state saved at an earlier revision of a schema ──
    //
    // `last` is a record of `schema_revised.scxml`, the third revision of a schema
    // whose second added `layout` (default `week`) and third `urgent` (default
    // `true`). A state saved by a build of an earlier revision restores, each field
    // added since at its default (docs/adr/0044). The Rust suite holds the same
    // fixtures.

    /**
     * [text] restored into a machine given the root's id, so a format-1 text, which
     * holds no id, saves again as the shared text does.
     */
    private fun <T> withRevised(text: String, body: (StaticSchemaRevisionStateMachine) -> T): T {
        val sm = StaticSchemaRevisionStateMachine(sessionId = ROOT, incarnation = FIXTURE_INCARNATION)
        try {
            sm.restore(SavedState.fromJson(text))
            return body(sm)
        } finally {
            sm.cleanup()
        }
    }

    /** What [sm]'s `last` holds, as a saved state writes it. */
    private fun lastOf(sm: StaticSchemaRevisionStateMachine): String = Json.write(sm.save().variable("last"))

    @Test
    fun aRecordOfASchemaThatGrewSavesTheTextEveryBackendSaves() {
        // A delivery of the first revision, as the scenario's first step: the
        // machine is at the third, so it names that revision and the revised shape.
        val sm = StaticSchemaRevisionStateMachine(sessionId = ROOT, incarnation = FIXTURE_INCARNATION)
        sm.initialize()
        try {
            sm.sendEventByName("reading.revised", EventMetadata(data = """{"level":4}"""))
            sm.tick()
            assertEquals(sharedFixture("static_schema_revision"), sm.save().toJson())
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aStateSavedAtTheFirstRevisionRestoresWithEveryLaterDefault() {
        // The same moment saved by a build whose schema had the level alone: it
        // restores, and the machine is the one the later build would have saved.
        withRevised(format1Fixture("static_schema_revision_first")) { sm ->
            assertEquals(sharedFixture("static_schema_revision"), sm.save().toJson())
            assertEquals(1u, sm.taken)
        }
    }

    @Test
    fun aStateSavedAtTheSecondRevisionKeepsItsLayoutAndTakesTheUrgency() {
        withRevised(format1Fixture("static_schema_revision_second")) { sm ->
            assertEquals("""{"level":5,"layout":"day","urgent":true}""", lastOf(sm))
            assertEquals(2u, sm.taken)
        }
    }

    @Test
    fun aQueuedDeliveryOfTheFirstRevisionTakesTheDefaultsWhenItIsDelivered() {
        // The external queue holds the data as the wire carried it; the lift reads
        // it with the defaults when the event is dequeued.
        withRevised(format1Fixture("static_schema_revision_first_queued")) { sm ->
            assertEquals("""{"level":4,"layout":"week","urgent":true}""", lastOf(sm))
            sm.tick()
            assertEquals("""{"level":5,"layout":"week","urgent":true}""", lastOf(sm))
            assertEquals(2u, sm.taken)
            assertEquals(0u, sm.refusals)
        }
    }

    @Test
    fun aStateOfALaterOrAnotherRevisionIsRefused() {
        fun refusalOf(text: String): String {
            val sm = StaticSchemaRevisionStateMachine()
            try {
                return assertThrows(StateRefusal::class.java) { sm.restore(SavedState.fromJson(text)) }.message!!
            } finally {
                sm.cleanup()
            }
        }
        // Saved by a build of a fourth revision this one does not know.
        val later = sharedFixture("static_schema_revision").replace("\"revision\":3", "\"revision\":4")
        assertTrue(refusalOf(later).contains("later than"))
        // A second revision that declared other fields than this build's second.
        val other = format1Fixture("static_schema_revision_second").replace(
            "d9ba6a71207a3f219929c8fda298d7a35c76cb7950cc287ae2fa8a8b8ff45ad7",
            "e511eddacf1d4e220c85f78c95988fe26a2a1319cf119cb085f1a84f4f197f8d",
        )
        assertTrue(refusalOf(other).contains("declared other members"))
        // A record saved at the first revision that holds a field the second added.
        val early = format1Fixture("static_schema_revision_first")
            .replace("""{"level":4}""", """{"level":4,"layout":"day"}""")
        val refusal = refusalOf(early)
        assertTrue(refusal.contains("'last' holds 'layout'"), refusal)
        // A state that names its revision under the first shape, which a reader that
        // predates revisions would have taken.
        val unmarked = sharedFixture("static_schema_revision").replace(
            "cb771df5efc33bf380bfd5a267ca027b408f8cd064bbc7eec5ca0266e23d06f5",
            "11dbc3cc8b1f883cc9da011d2d5c3968ac0eeb404a0f494deede91552cd6623d",
        )
        assertTrue(refusalOf(unmarked).contains("names revisions"))
    }

    // ── static_schema_pending: a waiting send saved at an earlier revision ──
    //
    // `last` is a record of `schema_signal.scxml`, whose second revision added the
    // urgency (default `true`), and whose level is of `enum_signal_level.scxml`,
    // whose second revision added `critical`. The shared fixture is the machine
    // saved, armed, by a build of the first revisions of both (docs/adr/0044). The
    // Rust suite holds the same.

    /** The wall-clock moment the pending fixture was saved at, as the Rust suite has it. */
    private val pendingSavedAtMs = 1_700_000_000_000L

    /** What [sm]'s `last` holds, as a saved state writes it. */
    private fun pendingLast(sm: StaticSchemaPendingStateMachine): String =
        Json.write(sm.save(pendingSavedAtMs).variable("last"))

    @Test
    fun aWaitingSendSavedAtTheFirstRevisionIsDeliveredWithTheLaterDefaults() {
        val sm = StaticSchemaPendingStateMachine()
        try {
            sm.clock = ManualClock(0)
            sm.restore(SavedState.fromJson(format1Fixture("static_schema_pending_first")), pendingSavedAtMs)
            // The record saved without the urgency takes its default.
            assertEquals("""{"level":"low","count":0,"urgent":true}""", pendingLast(sm))
            assertEquals(0u, sm.taken)
            // The send still waits its second, and its data, which lacks the
            // urgency, is lifted with the default when it is delivered.
            sm.advanceTimeMs(999)
            assertEquals(0u, sm.taken, "not due yet")
            sm.advanceTimeMs(1)
            assertEquals(1u, sm.taken, "delivered at its moment")
            assertEquals(0u, sm.refusals)
            assertEquals("""{"level":"high","count":7,"urgent":true}""", pendingLast(sm))
            // Saved again, the state names both revisions it now holds: the
            // schema's by its event, then the enum's by its document, relative
            // to the machine's.
            val saved = sm.save(pendingSavedAtMs + 1000)
            assertEquals(
                listOf("signal.raised" to 2, "enum:enum_signal_level.scxml" to 2),
                saved.revisions.map { (key, revision) -> key to revision.revision },
            )
            // The revised shape of format 2, which names the enum by its document, as
            // the Rust suite holds it; the format-1 text this restored from named it
            // by its alias, under another shape.
            assertEquals("3fbeae2b4200145eef7af1a2e393f315a5466a7f5ff65b7bcabbb7ed2e75c9fa", saved.shape)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aValueOfAVariantItsSavedRevisionLacksIsRefused() {
        // `critical` came with the enum's second revision, so a state saved at the
        // first cannot hold it.
        val text = format1Fixture("static_schema_pending_first")
            .replace("\"level\":\"low\"", "\"level\":\"critical\"")
        val sm = StaticSchemaPendingStateMachine()
        try {
            sm.clock = ManualClock(0)
            val refusal = assertThrows(StateRefusal::class.java) {
                sm.restore(SavedState.fromJson(text), pendingSavedAtMs)
            }
            assertTrue(refusal.message!!.contains("'last.level' holds 'critical'"), refusal.message)
        } finally {
            sm.cleanup()
        }
    }

    // ── static_enum: a variable that holds a variant of an imported enum ──

    private fun layouts(): StaticEnumStateMachine {
        val sm = StaticEnumStateMachine(sessionId = ROOT, incarnation = FIXTURE_INCARNATION)
        sm.initialize()
        return sm
    }

    private fun send(sm: StaticEnumStateMachine, event: StaticEnumEvent) {
        sm.send(event)
        sm.tick()
    }

    @Test
    fun anEnumVariableStartsAtItsVariantAndTheSnapshotCarriesIt() {
        val sm = layouts()
        try {
            assertEquals(StaticEnumViewModeEnum.MONTH, sm.layout)
            assertEquals(
                StaticEnumViewModeEnum.MONTH,
                sm.snapshot.value.data.layout,
                "a host reads the variable as the machine's own enum type",
            )
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun anEnumVariableIsSavedAsTheNameTheDocumentDeclares() {
        // The same run the Rust suite makes: `agenda_list`, with its
        // underscore, is the document's name for the variant, not the constant
        // this backend spells (`AGENDA_LIST`) nor Rust's (`AgendaList`).
        val sm = layouts()
        try {
            send(sm, StaticEnumEvent.Swap)
            send(sm, StaticEnumEvent.Agenda)
            assertEquals(StaticEnumViewModeEnum.AGENDA_LIST, sm.layout)
            assertEquals(sharedFixture("static_enum"), sm.save().toJson())
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aStateAnotherBackendSavedHoldsAnEnumThatIsRestored() {
        val sm = StaticEnumStateMachine()
        try {
            sm.restore(SavedState.fromJson(sharedFixture("static_enum")))
            assertEquals(StaticEnumViewModeEnum.AGENDA_LIST, sm.layout)
            // `previous` is the machine's own and was restored too: back goes to it.
            send(sm, StaticEnumEvent.Back)
            assertEquals(StaticEnumViewModeEnum.WEEK, sm.layout)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aSavedEnumValueThatIsNotADeclaredVariantIsRefusedAndTheMachineIsLeftAsItWas() {
        for ((written, wanted) in listOf(
            // Not a variant of the enum at all.
            "\"layout\":\"yearly\"" to "is not a variant of ViewMode",
            // The constant a backend spells for it is not the name the
            // document declares, so it is not what a saved state holds.
            "\"layout\":\"AgendaList\"" to "is not a variant of ViewMode",
            "\"layout\":\"AGENDA_LIST\"" to "is not a variant of ViewMode",
            // A number is not a name.
            "\"layout\":3" to "is not a text",
        )) {
            val text = sharedFixture("static_enum").replace("\"layout\":\"agenda_list\"", written)
            val sm = StaticEnumStateMachine()
            try {
                val refusal = assertThrows(StateRefusal::class.java) { sm.restore(SavedState.fromJson(text)) }
                assertTrue(refusal.message!!.contains(wanted), "$written: ${refusal.message}")
                assertTrue(refusal.message!!.contains("layout"), "names the variable: ${refusal.message}")
                assertEquals(StaticEnumViewModeEnum.MONTH, sm.layout, "nothing was written")
            } finally {
                sm.cleanup()
            }
        }
    }

    @Test
    fun aStateSavedFromAnotherDocumentIsRefused() {
        val sm = StaticCounterStateMachine()
        try {
            val refusal = assertThrows(StateRefusal::class.java) {
                sm.restore(SavedState.fromJson(sharedFixture("static_list")))
            }
            assertTrue(refusal.message!!.contains("shape"), refusal.message)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aListLongerThanItsBoundIsRefusedAndTheMachineIsLeftAsItWas() {
        // A machine never holds more than sce:capacity="3"; a saved state that
        // claims it did is not one this machine wrote. `refusals` reads before
        // `picked` fails, and still nothing is written.
        val text = sharedFixture("static_list").replace("\"picked\":[4,2]", "\"picked\":[1,2,3,4]")
        val sm = StaticListStateMachine()
        try {
            val refusal = assertThrows(StateRefusal::class.java) { sm.restore(SavedState.fromJson(text)) }
            assertTrue(refusal.message!!.contains("bounded by"), refusal.message)
            assertEquals(emptyList<UByte>(), sm.picked)
            assertEquals(0u, sm.count)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aStringLongerThanItsBoundIsRefusedInBytesAndTheMachineIsLeftAsItWas() {
        // A machine never holds more than sce:capacity="4" UTF-8 bytes in `title`,
        // so a saved state that claims it did is not one this machine wrote. The
        // bound counts bytes, not the UTF-16 units a Kotlin string is made of: two
        // characters of two bytes fit it, and an `é` and a `€` (five bytes) do not.
        val source = StaticStringCapacityStateMachine()
        source.initialize()
        val json = try {
            source.save().toJson()
        } finally {
            source.cleanup()
        }
        for ((claimed, fits) in listOf("abcd" to true, "éé" to true, "abcde" to false, "é€" to false)) {
            val text = json.replace("\"title\":\"ab\"", "\"title\":\"$claimed\"")
            val sm = StaticStringCapacityStateMachine()
            try {
                if (fits) {
                    sm.restore(SavedState.fromJson(text))
                    assertEquals(claimed, sm.title)
                } else {
                    val refusal = assertThrows(StateRefusal::class.java) { sm.restore(SavedState.fromJson(text)) }
                    assertTrue(refusal.message!!.contains("bounded by"), refusal.message)
                    assertEquals("ab", sm.title)
                }
            } finally {
                sm.cleanup()
            }
        }
    }

    // A byte string is its Latin-1 text (docs/adr/0005, decision 2): each character
    // is one byte, so four of them fit sce:capacity="4" whatever their code points
    // are, five do not, and a character past U+00FF is no byte at all.
    @Test
    fun aByteStringIsSavedAsLatin1TextAndRefusedPastItsBoundOrAByte() {
        val source = StaticBytesStateMachine()
        source.initialize()
        val json = try {
            source.save().toJson()
        } finally {
            source.cleanup()
        }
        for ((claimed, fits) in listOf("abcd" to true, "éÿ\u0080ÿ" to true, "abcde" to false, "é€" to false)) {
            val text = json.replace("\"tail\":\"xy\"", "\"tail\":\"$claimed\"")
            val sm = StaticBytesStateMachine()
            try {
                if (fits) {
                    sm.restore(SavedState.fromJson(text))
                    val bytes = claimed.map { it.code.toByte() }.toByteArray()
                    assertArrayEquals(bytes, sm.tail)
                    // Written back, and read again, as the same bytes: none became another.
                    val again = StaticBytesStateMachine()
                    try {
                        again.restore(SavedState.fromJson(sm.save().toJson()))
                        assertArrayEquals(bytes, again.tail)
                    } finally {
                        again.cleanup()
                    }
                } else {
                    val refusal = assertThrows(StateRefusal::class.java) { sm.restore(SavedState.fromJson(text)) }
                    assertTrue(refusal.message!!.contains("tail"), refusal.message)
                    assertArrayEquals("xy".toByteArray(), sm.tail)
                }
            } finally {
                sm.cleanup()
            }
        }
    }

    // A host that is handed a byte string is handed a copy of it: the array is the
    // machine's own, and a write into it would change the variable behind its bound.
    @Test
    fun aHostThatWritesIntoAByteStringItWasHandedChangesNothingOfTheMachine() {
        val sm = StaticBytesStateMachine()
        sm.initialize()
        try {
            sm.frame[0] = 'z'.code.toByte()
            assertArrayEquals("ab".toByteArray(), sm.frame)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aRecordStringFieldLongerThanItsBoundIsRefusedInBytesAndTheMachineIsLeftAsItWas() {
        // A machine never holds more than the sce:max-size="8" UTF-8 bytes its schema
        // declares in `last.label`, so a saved state that claims it did is not one
        // this machine wrote. The bound counts bytes: seven bytes in three characters
        // fit it, and nine bytes in four do not.
        val source = StaticRecordStringStateMachine()
        source.initialize()
        val json = try {
            source.save().toJson()
        } finally {
            source.cleanup()
        }
        for ((claimed, fits) in listOf("abcdefgh" to true, "é€é" to true, "abcdefghi" to false, "é€éé" to false)) {
            val text = json.replace("\"label\":\"a\"", "\"label\":\"$claimed\"")
            val sm = StaticRecordStringStateMachine()
            try {
                if (fits) {
                    sm.restore(SavedState.fromJson(text))
                    assertEquals(claimed, sm.last.label)
                } else {
                    val refusal = assertThrows(StateRefusal::class.java) { sm.restore(SavedState.fromJson(text)) }
                    assertTrue(refusal.message!!.contains("last.label"), refusal.message)
                    assertTrue(refusal.message!!.contains("bounded by"), refusal.message)
                    assertEquals("a", sm.last.label)
                }
            } finally {
                sm.cleanup()
            }
        }
    }

    @Test
    fun aRecordBytesFieldLongerThanItsBoundOrHoldingNoByteIsRefusedAndTheMachineIsLeftAsItWas() {
        // A machine never holds more than the sce:max-size="8" bytes its schema
        // declares in `last.frame`, so a saved state that claims it did is not one this
        // machine wrote, and a character past U+00FF is no byte at all.
        val source = StaticRecordBytesStateMachine()
        source.initialize()
        val json = try {
            source.save().toJson()
        } finally {
            source.cleanup()
        }
        for ((claimed, fits) in listOf("abcdefgh" to true, "éÿ\u0080ÿ" to true, "abcdefghi" to false, "é€" to false)) {
            val text = json.replace("\"frame\":\"ab\"", "\"frame\":\"$claimed\"")
            val sm = StaticRecordBytesStateMachine()
            try {
                if (fits) {
                    sm.restore(SavedState.fromJson(text))
                    assertArrayEquals(claimed.map { it.code.toByte() }.toByteArray(), sm.last.frame)
                } else {
                    val refusal = assertThrows(StateRefusal::class.java) { sm.restore(SavedState.fromJson(text)) }
                    assertTrue(refusal.message!!.contains("last.frame"), refusal.message)
                    assertArrayEquals("ab".toByteArray(), sm.last.frame)
                }
            } finally {
                sm.cleanup()
            }
        }
    }

    @Test
    fun aHostThatWritesIntoARecordsBytesItWasHandedChangesNothingOfTheMachine() {
        // The array is the machine's own, and a write into it would change the record
        // behind the bound the machine keeps: a record, and each record of a list, is
        // handed out with a copy of its bytes. Two records of the same bytes are equal.
        val sm = StaticRecordBytesStateMachine()
        sm.initialize()
        try {
            sm.send(StaticRecordBytesEvent.Keep)
            sm.tick()
            sm.last.frame[0] = 'z'.code.toByte()
            sm.frames[0].frame[0] = 'z'.code.toByte()
            assertArrayEquals("ab".toByteArray(), sm.last.frame)
            assertArrayEquals("ab".toByteArray(), sm.frames[0].frame)
            assertEquals(sm.last, sm.frames[0])
            assertEquals(sm.last.hashCode(), sm.frames[0].hashCode())
            sm.send(StaticRecordBytesEvent.Fill)
            sm.tick()
            assertTrue(sm.last != sm.frames[0])
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aHostThatWritesIntoTheBytesItRaisedAnEventWithChangesNothingOfTheMachine() {
        // The array a payload carries is the host's own, and the machine reads it into a
        // variable, a record's field and a whole record: each holds a copy, so a host
        // that kept the array and wrote into it changes none of them, and the bound the
        // machine judged when it read the bytes still describes what it holds.
        val sm = StaticPayloadBytesStateMachine()
        sm.initialize()
        try {
            val toVariable = "wxyz".toByteArray()
            sm.raiseFramedTaken(100.toUByte(), toVariable)
            sm.tick()
            toVariable[0] = 'X'.code.toByte()
            assertArrayEquals("wxyz".toByteArray(), sm.held)

            val toField = "abcd".toByteArray()
            sm.raiseFramedTaken(7.toUByte(), toField)
            sm.tick()
            toField[0] = 'X'.code.toByte()
            assertArrayEquals("abcd".toByteArray(), sm.last.frame)

            val whole = "whole".toByteArray()
            sm.raiseFramedTaken(200.toUByte(), whole)
            sm.tick()
            whole[0] = 'X'.code.toByte()
            assertArrayEquals("whole".toByteArray(), sm.last.frame)
            assertArrayEquals("whole".toByteArray(), sm.frames[0].frame)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aConfigurationThatIsNotOneOfTheDocumentIsRefused() {
        val text = sharedFixture("static_list").replace("[\"collecting\"]", "[\"nowhere\"]")
        val sm = StaticListStateMachine()
        try {
            val refusal = assertThrows(StateRefusal::class.java) { sm.restore(SavedState.fromJson(text)) }
            assertTrue(refusal.message!!.contains("nowhere"), refusal.message)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aMachineThatIsNotRunningIsNotSavedAndAStartedOneIsNotRestored() {
        val fresh = StaticCounterStateMachine()
        val list = StaticListStateMachine()
        list.initialize()
        try {
            assertThrows(StateRefusal::class.java) { fresh.save() }
            assertThrows(StateRefusal::class.java) {
                list.restore(SavedState.fromJson(sharedFixture("static_list")))
            }
            listOf(1, 2, 3).forEach { pick(list, it) }
            list.send(StaticListEvent.Full)
            list.tick()
            assertThrows(StateRefusal::class.java, { list.save() }, "ended at a top-level <final>")
        } finally {
            fresh.cleanup()
            list.cleanup()
        }
    }

    // ── what a <history> recorded is part of the saved state ────────────────

    /**
     * The run `static_history.scxml` describes: `last`, `deepest` and
     * `crew_all` all recorded, standing in `paused`.
     */
    private val historyRun = listOf(
        StaticHistoryEvent.Faster,
        StaticHistoryEvent.Boost,
        StaticHistoryEvent.Pause,
        StaticHistoryEvent.Work,
        StaticHistoryEvent.LeftNext,
        StaticHistoryEvent.RightNext,
        StaticHistoryEvent.Break,
    )

    private fun historyDrive(sm: StaticHistoryStateMachine, events: List<StaticHistoryEvent>) {
        for (event in events) {
            sm.send(event)
            sm.tick()
        }
    }

    /** A machine restored from the shared fixture's text, and cleaned up after [body]. */
    private fun <T> withRestoredHistory(saved: SavedState = SavedState.fromJson(sharedFixture("static_history")), body: (StaticHistoryStateMachine) -> T): T {
        val sm = StaticHistoryStateMachine()
        try {
            sm.restore(saved)
            return body(sm)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aHistoryIsSavedWithTheMachineAsTheTextEveryBackendSaves() {
        val sm = StaticHistoryStateMachine(sessionId = ROOT, incarnation = FIXTURE_INCARNATION)
        sm.initialize()
        try {
            historyDrive(sm, historyRun)
            assertEquals(sharedFixture("static_history"), sm.save().toJson())
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aMachineThatHasExitedNothingRecordsNoHistory() {
        val sm = StaticHistoryStateMachine()
        sm.initialize()
        try {
            assertEquals(emptyMap<String, List<String>>(), sm.save().history)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aRestoredMachineResumesThroughEachHistoryAsTheSavedOneWould() {
        // Shallow: the child `fast` was active, and entering it takes its
        // initial child.
        withRestoredHistory { sm ->
            historyDrive(sm, listOf(StaticHistoryEvent.ResumeLast))
            assertTrue(StaticHistoryState.Cruise in sm.snapshot.value.configuration, "${sm.snapshot.value}")
            assertEquals(1u.toUByte(), sm.resumed)
        }
        // Deep: the atomic state itself.
        withRestoredHistory { sm ->
            historyDrive(sm, listOf(StaticHistoryEvent.ResumeDeep))
            assertTrue(StaticHistoryState.Burst in sm.snapshot.value.configuration, "${sm.snapshot.value}")
        }
        // Deep, below a <parallel>: one state in EACH region.
        withRestoredHistory { sm ->
            historyDrive(sm, listOf(StaticHistoryEvent.ResumeCrew))
            val configuration = sm.snapshot.value.configuration
            assertTrue(StaticHistoryState.L2 in configuration && StaticHistoryState.R2 in configuration, "$configuration")
            assertTrue(StaticHistoryState.L1 !in configuration && StaticHistoryState.R1 !in configuration, "$configuration")
        }
    }

    @Test
    fun aHistoryThatWasNeverRecordedTakesItsDefaultAfterARestore() {
        // Saved before any exit of `running`, `last` has nothing recorded, so
        // resuming through it takes its default transition, as an unsaved
        // machine would.
        val shared = SavedState.fromJson(sharedFixture("static_history"))
        val saved = SavedState(
            shape = shared.shape,
            configuration = shared.configuration,
            current = shared.current,
            variables = shared.variables,
            history = shared.history.filterKeys { it != "last" },
            external = shared.external,
        )
        withRestoredHistory(saved) { sm ->
            historyDrive(sm, listOf(StaticHistoryEvent.ResumeLast))
            assertTrue(StaticHistoryState.Slow in sm.snapshot.value.configuration, "${sm.snapshot.value}")
        }
    }

    @Test
    fun aSavedHistorySurvivesItsMachineBeingSavedAgain() {
        withRestoredHistory { sm ->
            assertEquals(sharedFixture("static_history"), sm.save().toJson(), "restoring and saving again changes nothing")
            historyDrive(sm, listOf(StaticHistoryEvent.ResumeLast, StaticHistoryEvent.Pause))
            assertEquals(
                mapOf(
                    "crew_all" to listOf("l2", "r2"),
                    "deepest" to listOf("cruise"),
                    "last" to listOf("fast"),
                ),
                sm.save().history,
                "resumed through `last`, then left `running` again: `deepest` now records `cruise`",
            )
        }
    }

    /** The refusal a restore of `static_history` answers with once `history` is [entries]. */
    private fun refusedHistory(vararg entries: Pair<String, List<String>>): String {
        val shared = SavedState.fromJson(sharedFixture("static_history"))
        val saved = SavedState(
            shape = shared.shape,
            configuration = shared.configuration,
            current = shared.current,
            variables = shared.variables,
            history = linkedMapOf(*entries),
            external = shared.external,
        )
        val sm = StaticHistoryStateMachine()
        try {
            val refusal = assertThrows(StateRefusal::class.java) { sm.restore(saved) }
            // A refused restore leaves the machine as it was: never started.
            assertThrows(StateRefusal::class.java) { sm.save() }
            return refusal.message!!
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aHistoryTheDocumentDoesNotDeclareIsRefused() {
        assertTrue(refusedHistory("nowhere" to listOf("fast")).contains("does not declare"))

        // A document with no <history> refuses a state that records one.
        val counter = StaticCounterStateMachine()
        counter.initialize()
        val restored = StaticCounterStateMachine()
        try {
            ticks(counter, 1)
            val saved = counter.save()
            val withHistory = SavedState(
                shape = saved.shape,
                configuration = saved.configuration,
                current = saved.current,
                variables = saved.variables,
                history = mapOf("last" to listOf("counting")),
                external = saved.external,
            )
            val refusal = assertThrows(StateRefusal::class.java) { restored.restore(withHistory) }
            assertTrue(refusal.message!!.contains("does not declare"), refusal.message)
        } finally {
            counter.cleanup()
            restored.cleanup()
        }
    }

    @Test
    fun aHistoryNamingAStateTheDocumentLacksIsRefused() {
        assertTrue(refusedHistory("last" to listOf("warp")).contains("warp"))
    }

    @Test
    fun aHistoryThatRecordsNothingOrAStateTwiceIsRefused() {
        assertTrue(refusedHistory("last" to emptyList()).contains("at least one"))
        assertTrue(refusedHistory("last" to listOf("fast", "fast")).contains("twice"))
    }

    @Test
    fun aHistoryNamingAStateOutsideItsParentIsRefused() {
        assertTrue(refusedHistory("last" to listOf("l1")).contains("not below"))
        // The parent itself is below nothing.
        assertTrue(refusedHistory("last" to listOf("running")).contains("not below"))
    }

    @Test
    fun aShallowHistoryRecordsChildrenAndADeepOneAtomicStates() {
        assertTrue(refusedHistory("last" to listOf("cruise")).contains("a shallow history records the children"))
        assertTrue(refusedHistory("deepest" to listOf("fast")).contains("a deep history records atomic states"))
    }

    @Test
    fun aHistoryThatIsPartOfNoConfigurationIsRefused() {
        // `running` holds one active child, and these are in two.
        assertTrue(refusedHistory("deepest" to listOf("slow", "burst")).contains("no configuration"))
        // A <parallel> holds every region, and this is one of two.
        assertTrue(refusedHistory("crew_all" to listOf("l2")).contains("no configuration"))
        // Two states of one region.
        assertTrue(refusedHistory("crew_all" to listOf("l1", "l2", "r1")).contains("no configuration"))
    }

    @Test
    fun aSavedStateWhoseObjectRepeatsANameIsNotThisFormat() {
        // `{"last":[..],"last":[..]}` has no single meaning: a reader that took
        // the first and one that took the last would restore two machines from
        // one text, so neither backend reads it.
        val text = sharedFixture("static_history").replace("\"last\":[\"fast\"]", "\"last\":[\"fast\"],\"last\":[\"slow\"]")
        val refusal = assertThrows(StateRefusal::class.java) { SavedState.fromJson(text) }
        assertTrue(refusal.message!!.contains("appears twice"), refusal.message)
    }

    // ── a delayed <send> still waiting is part of the saved state ───────────
    //
    // `static_timers.scxml` arms four on entering `waiting`; each appends a
    // digit to `trace` when delivered, so the number says which arrived and in
    // what order. Everything runs on a host-owned clock, so no case sleeps and
    // none depends on how loaded the machine is.

    /** The wall-clock moment the shared fixtures were saved at, as the Rust suite has it: 2023-11-14T22:13:20Z. */
    private val savedAtMs = 1_700_000_000_000L

    private fun timers(): StaticTimersStateMachine {
        val sm = StaticTimersStateMachine(sessionId = ROOT, incarnation = FIXTURE_INCARNATION)
        sm.clock = ManualClock(0)
        sm.initialize()
        return sm
    }

    /** [text] restored [elapsedMs] of wall-clock time after it was saved, into a process whose own clock starts at 0. */
    private fun <T> withRestoredTimers(text: String, elapsedMs: Long, body: (StaticTimersStateMachine) -> T): T {
        val sm = StaticTimersStateMachine()
        try {
            sm.clock = ManualClock(0)
            sm.restore(SavedState.fromJson(text), savedAtMs + elapsedMs)
            return body(sm)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aWaitingSendIsSavedAsTheWallClockMomentItComesDue() {
        // The same runs the Rust suite makes, saving the shared fixtures' text
        // byte for byte: four sends in the order they would be delivered,
        // `beat` ahead of `echo` since they are due together and were sent in
        // that order.
        val sm = timers()
        try {
            assertEquals(sharedFixture("static_timers"), sm.save(savedAtMs).toJson())

            // 1.5 s later `inner` has been delivered. What is left is due at
            // the same wall-clock moments as before, because the moment is what
            // is saved — a restore is told the time, not the wait.
            sm.advanceTimeMs(1500)
            assertEquals(1u, sm.trace)
            assertEquals(sharedFixture("static_timers_midway"), sm.save(savedAtMs + 1500).toJson())
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aSaveWithoutAClockReadsTheWallClock() {
        val sm = timers()
        try {
            val before = SavedState.wallClockMs()
            val saved = sm.save()
            val after = SavedState.wallClockMs()
            // `inner` waits 1 s on an engine whose clock is at 0.
            val due = saved.pending[0].due
            assertTrue(due in (before + 1000)..(after + 1000), "due $due is not 1 s past the wall clock at the save ($before..$after)")
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aRestoredMachineDeliversEachWaitingSendWhenItsMomentComes() {
        // Back 500 ms after the save: `inner` has 500 ms left, `beat` and
        // `echo` 1500, `timeout` 4500.
        withRestoredTimers(sharedFixture("static_timers"), 500) { sm ->
            assertEquals(0u, sm.trace)
            sm.advanceTimeMs(499)
            assertEquals(0u, sm.trace, "`inner` is not due yet")
            sm.advanceTimeMs(1)
            assertEquals(1u, sm.trace, "`inner`, at 500 ms")
            sm.advanceTimeMs(999)
            assertEquals(1u, sm.trace, "`beat` and `echo` are not due")
            sm.advanceTimeMs(1)
            assertEquals(124u, sm.trace, "`beat` then `echo`, at 1500 ms")
            assertTrue(!sm.isInFinalState)
            sm.advanceTimeMs(3000)
            assertEquals(1243u, sm.trace, "`timeout`, at 4500 ms")
            assertTrue(sm.isInFinalState)
        }
    }

    @Test
    fun aSendAlreadyDueWhenTheMachineComesBackIsDeliveredInItsOrder() {
        // A minute away: every wait ran out while the process was dead. Each is
        // delivered, one macrostep apart, in the order the saved machine would
        // have — `beat` ahead of `echo`, which were due together.
        withRestoredTimers(sharedFixture("static_timers"), 60_000) { sm ->
            assertEquals(0u, sm.trace, "nothing is delivered by restoring")
            sm.advanceTimeMs(0)
            assertEquals(1243u, sm.trace)
            assertTrue(sm.isInFinalState)
        }
    }

    @Test
    fun aWaitThatWasHalfOverWhenSavedHasTheRestToRun() {
        // Saved 1.5 s in with `inner` delivered and `trace` 1; restored at once.
        withRestoredTimers(sharedFixture("static_timers_midway"), 1500) { sm ->
            assertEquals(1u, sm.trace)
            sm.advanceTimeMs(499)
            assertEquals(1u, sm.trace)
            sm.advanceTimeMs(1)
            assertEquals(124u, sm.trace, "`beat` then `echo`")
            sm.advanceTimeMs(3000)
            assertEquals(1243u, sm.trace)
        }
    }

    @Test
    fun aRestoredSendCanStillBeCancelledByItsId() {
        // `stop` cancels `timer`, so what was saved has to carry the id it names.
        withRestoredTimers(sharedFixture("static_timers"), 0) { sm ->
            sm.send(StaticTimersEvent.Stop)
            sm.tick()
            sm.advanceTimeMs(60_000)
            assertEquals(124u, sm.trace, "`timeout` was cancelled")
            assertTrue(!sm.isInFinalState)
        }
    }

    @Test
    fun aMachineRestoredFromATextSavesThatTextAgain() {
        // Nothing is lost on the way through: the order, the moments and the
        // ids a second save writes are the first's.
        for ((machine, elapsed) in listOf("static_timers" to 0L, "static_timers_midway" to 1500L)) {
            withRestoredTimers(sharedFixture(machine), elapsed) { sm ->
                assertEquals(sharedFixture(machine), sm.save(savedAtMs + elapsed).toJson())
            }
        }
    }

    @Test
    fun aWaitingSendNamingAnEventTheDocumentLacksIsRefused() {
        val text = sharedFixture("static_timers").replace("\"event\":\"beat\"", "\"event\":\"warp\"")
        val sm = StaticTimersStateMachine()
        try {
            val refusal = assertThrows(StateRefusal::class.java) { sm.restore(SavedState.fromJson(text), savedAtMs) }
            assertTrue(refusal.message!!.contains("pending[1]"), refusal.message)
            assertTrue(refusal.message!!.contains("warp"), refusal.message)
            // A refused restore leaves the machine as it was: never started.
            assertThrows(StateRefusal::class.java) { sm.save() }
        } finally {
            sm.cleanup()
        }
    }

    // ── static_optional: values that may be absent (docs/adr/0055, step 6) ──

    /**
     * `static_optional` after the run its shared fixture is saved at: `due.set`
     * with a day and no title or status, then with a title and a status and no
     * day. Each element stands absent and present in its variables, in its record
     * and in its list of records.
     */
    private fun optionalRun(): StaticOptionalStateMachine {
        val sm = StaticOptionalStateMachine(sessionId = ROOT, incarnation = FIXTURE_INCARNATION)
        sm.initialize()
        for (data in listOf(
            """{"id":1,"due":"12","title":null,"status":null}""",
            """{"id":2,"due":null,"title":"later","status":"in_progress"}""",
        )) {
            sm.sendEventByName("due.set", EventMetadata(data = data))
            sm.tick()
        }
        return sm
    }

    /** The record each delivery of [optionalRun] wrote, in order. */
    private val optionalRecords = listOf(
        StaticOptionalDueRecord(1u, 12L, null, null),
        StaticOptionalDueRecord(2u, null, "later", StaticOptionalStatusEnum.IN_PROGRESS),
    )

    @Test
    fun aValueThatMayBeAbsentIsSavedAsNullOrAsItsPresentValue() {
        // The same run the Rust suite makes, which writes the shared text.
        val sm = optionalRun()
        try {
            assertEquals(null, sm.due)
            assertEquals(optionalRecords, sm.items)
            assertEquals(sharedFixture("static_optional"), sm.save().toJson())
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aSavedAbsentValueIsRestoredAbsentAndAPresentOnePresent() {
        val sm = StaticOptionalStateMachine()
        try {
            sm.restore(SavedState.fromJson(sharedFixture("static_optional")))
            assertEquals(null, sm.due)
            assertEquals(7L, sm.other)
            assertEquals("later", sm.title)
            assertEquals(StaticOptionalStatusEnum.IN_PROGRESS, sm.status)
            assertEquals(null, sm.echoTitle)
            assertEquals(null, sm.echoStatus)
            assertEquals(optionalRecords[1], sm.item)
            assertEquals(optionalRecords, sm.items)
            // What was restored is saved as it was read.
            assertEquals(sharedFixture("static_optional"), sm.save().toJson())
            // The restored machine carries on: `due.clear` takes `other`,
            // `status` and the record's day to absent.
            sm.sendEventByName("due.clear")
            sm.tick()
            assertEquals(null, sm.other)
            assertEquals(null, sm.status)
            assertEquals(null, sm.item.due)
        } finally {
            sm.cleanup()
        }
    }

    /**
     * `static_optional_unwidened`, `static_optional` with each optional value of
     * the type a present value of it is (docs/adr/0055, section 6), after `keep`
     * put its record in its list.
     */
    private fun unwidened(): StaticOptionalUnwidenedStateMachine {
        val sm = StaticOptionalUnwidenedStateMachine()
        sm.initialize()
        sm.sendEventByName("keep")
        sm.tick()
        return sm
    }

    @Test
    fun aWidenedMachineHasTheShapeOfTheMachineBeforeTheWidening() {
        // A saved shape names an optional value by the type a present value of
        // it is, in both formats, so the widening moved neither.
        val before = StaticOptionalUnwidenedStateMachine()
        val widened = StaticOptionalStateMachine()
        try {
            assertEquals(before.savedShape.first, widened.savedShape.first)
            assertEquals(before.savedShape.revised, widened.savedShape.revised)
            assertEquals(before.savedShape.format2First, widened.savedShape.format2First)
            assertEquals(before.savedShape.format2Revised, widened.savedShape.format2Revised)
        } finally {
            before.cleanup()
            widened.cleanup()
        }
    }

    @Test
    fun aStateSavedBeforeTheWideningRestoresWithEveryValuePresent() {
        val before = unwidened()
        val widened = StaticOptionalStateMachine()
        try {
            widened.restore(throughJson(before.save()))
            assertEquals(12L, widened.due)
            assertEquals(7L, widened.other)
            assertEquals("later", widened.title)
            assertEquals(StaticOptionalStatusEnum.IN_PROGRESS, widened.status)
            assertEquals("echo", widened.echoTitle)
            assertEquals(StaticOptionalStatusEnum.DONE, widened.echoStatus)
            val item = StaticOptionalDueRecord(2u, 3L, "first", StaticOptionalStatusEnum.OPEN)
            assertEquals(item, widened.item)
            assertEquals(listOf(item), widened.items)
        } finally {
            before.cleanup()
            widened.cleanup()
        }
    }

    @Test
    fun aSavedNullIsRefusedWhereTheRestoringTypeIsNotOptional() {
        // A state saved after the widening, restored into the build from before
        // it: refused at its first absent value, `due`, naming it.
        val first = StaticOptionalUnwidenedStateMachine()
        try {
            val refusal = assertThrows(StateRefusal::class.java) {
                first.restore(SavedState.fromJson(sharedFixture("static_optional")))
            }
            assertTrue(refusal.message!!.contains("'due' is absent (null)"), refusal.message)
            // A refused restore leaves the machine as it was: never started.
            assertThrows(StateRefusal::class.java) { first.save() }
        } finally {
            first.cleanup()
        }
        // ... and a record's field, in a state otherwise whole.
        val before = unwidened()
        val whole = try {
            before.save().toJson()
        } finally {
            before.cleanup()
        }
        val text = whole.replace("\"item\":{\"id\":2,\"due\":\"3\"", "\"item\":{\"id\":2,\"due\":null")
        assertTrue(text != whole, "the record's field is written")
        val second = StaticOptionalUnwidenedStateMachine()
        try {
            val refusal = assertThrows(StateRefusal::class.java) { second.restore(SavedState.fromJson(text)) }
            assertTrue(refusal.message!!.contains("'item.due' is absent (null)"), refusal.message)
        } finally {
            second.cleanup()
        }
    }

    // ── static_optional_record: a record that may be absent (docs/adr/0055, step 9) ──
    //
    // `pick` and `found` are `optional<record:Item>`, `draft` a record that is never
    // absent. The shared fixture holds `found` absent and `pick` present beside the
    // machine's other values: `null` where the record is absent, the object of its
    // fields where it is present, as a record variable is saved.

    /** The two items the shared fixture's list holds. */
    private val pickedItems = listOf(
        StaticOptionalRecordItemRecord(1u, "alpha", 2),
        StaticOptionalRecordItemRecord(2u, "beta", 6),
    )

    @Test
    fun anAbsentRecordIsRestoredAbsentAndAPresentOneAsTheObjectOfItsFields() {
        val sm = StaticOptionalRecordStateMachine()
        try {
            sm.restore(SavedState.fromJson(sharedFixture("static_optional_record")))
            assertEquals(null, sm.found)
            assertEquals(StaticOptionalRecordItemRecord(2u, "bumped", 7), sm.pick)
            assertEquals(StaticOptionalRecordItemRecord(3u, "gamma", 9), sm.draft)
            assertEquals(pickedItems, sm.items)
            // What was restored is saved as it was read.
            assertEquals(sharedFixture("static_optional_record"), sm.save().toJson())
            // The restored machine carries on: `pick.clear` makes the record absent,
            // and `pick.bump` then writes nothing through it.
            sm.sendEventByName("pick.clear")
            sm.tick()
            assertEquals(null, sm.pick)
            sm.sendEventByName("pick.bump")
            sm.tick()
            assertEquals(null, sm.pick)
            // A record put into `pick` is a copy: the list keeps the item it held.
            sm.sendEventByName("pick.second")
            sm.tick()
            assertEquals(pickedItems[1], sm.pick)
            sm.sendEventByName("pick.bump")
            sm.tick()
            assertEquals(StaticOptionalRecordItemRecord(2u, "bumped", 7), sm.pick)
            assertEquals(pickedItems, sm.items)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aStateOfTheFirstFormatHoldingAnOptionalRecordRestoresAsTheSecondDoes() {
        val sm = StaticOptionalRecordStateMachine()
        try {
            sm.restore(SavedState.fromJson(format1Fixture("static_optional_record")))
            assertEquals(null, sm.found)
            assertEquals(StaticOptionalRecordItemRecord(2u, "bumped", 7), sm.pick)
            assertEquals(pickedItems, sm.items)
        } finally {
            sm.cleanup()
        }
    }

    @Test
    fun aSavedNullIsRefusedWhereARecordIsNeverAbsentAndAnOptionalRecordMissingAFieldIsRefused() {
        val whole = sharedFixture("static_optional_record")
        // `draft` is a record, never absent: a `null` there is refused.
        val absentDraft = whole.replace(
            "\"draft\":{\"id\":3,\"title\":\"gamma\",\"count\":9}",
            "\"draft\":null",
        )
        assertTrue(absentDraft != whole, "the record variable is written")
        val first = StaticOptionalRecordStateMachine()
        try {
            val refusal = assertThrows(StateRefusal::class.java) { first.restore(SavedState.fromJson(absentDraft)) }
            assertTrue(refusal.message!!.contains("'draft'"), refusal.message)
            // A refused restore leaves the machine as it was: never started.
            assertThrows(StateRefusal::class.java) { first.save() }
        } finally {
            first.cleanup()
        }
        // `pick` is an optional record: what it holds is a record or `null`, and
        // anything else is refused, naming the field the record lacks.
        val partial = whole.replace(
            "\"pick\":{\"id\":2,\"title\":\"bumped\",\"count\":7}",
            "\"pick\":{\"id\":2,\"title\":\"bumped\"}",
        )
        assertTrue(partial != whole, "the optional record is written")
        val second = StaticOptionalRecordStateMachine()
        try {
            val refusal = assertThrows(StateRefusal::class.java) { second.restore(SavedState.fromJson(partial)) }
            assertTrue(refusal.message!!.contains("'pick'") && refusal.message!!.contains("count"), refusal.message)
        } finally {
            second.cleanup()
        }
    }
}
