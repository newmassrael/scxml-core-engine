// SCE-GENERATED — DO NOT EDIT
// source-hash: 62e03103e7bc5a5cfdea759659c59ac21d9f2ece6f829ec2fc21806230d09a5e
// source: statechart_host_invoker.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/host_processor/statechart_host_invoker.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: statechart_host_invoker.scxml:133 :: _machine

package com.sce.integration.statechart_host_invoker

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StatechartHostInvokerState : State {
    data object Done : StatechartHostInvokerState
    data object Evaluating : StatechartHostInvokerState
    data object Failing : StatechartHostInvokerState
    data object Invoking : StatechartHostInvokerState
    data object Locating : StatechartHostInvokerState
    data object Passing : StatechartHostInvokerState
    data object Refusing : StatechartHostInvokerState
    data object Timed : StatechartHostInvokerState
    data object Typed : StatechartHostInvokerState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StatechartHostInvokerEvent : Event {
    data object Again : StatechartHostInvokerEvent
    sealed interface Done : StatechartHostInvokerEvent {
        sealed interface Invoke : Done {
            data object Self : Invoke
            data object Gate : Invoke
            data object Job : Invoke
            data object Perm : Invoke
            data object Probe : Invoke
            data object Probe2 : Invoke
            data object Slow : Invoke
        }
    }
    sealed interface Error : StatechartHostInvokerEvent {
        data object Execution : Error
        sealed interface Invoke : Error {
            data object Self : Invoke
            data object Job : Invoke
            data object Slow : Invoke
        }
    }
    data object Evaluate : StatechartHostInvokerEvent
    data object Fail : StatechartHostInvokerEvent
    data object Forget : StatechartHostInvokerEvent
    data object Leak : StatechartHostInvokerEvent
    data object Leave : StatechartHostInvokerEvent
    data object Locate : StatechartHostInvokerEvent
    data object Pass : StatechartHostInvokerEvent
    data object Ping : StatechartHostInvokerEvent
    data object Refuse : StatechartHostInvokerEvent
    data object Retype : StatechartHostInvokerEvent
    data object Time : StatechartHostInvokerEvent
    data object Type : StatechartHostInvokerEvent
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `StatechartHostInvokerPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// StatechartHostInvokerDoneInvokePermPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `done.invoke.perm`. Consumers inject it via the `raiseDoneInvokePerm` seam
// on the machine — they never name this class directly.
data class StatechartHostInvokerDoneInvokePermPayload(val granted: Boolean)


// --- State Machine (W3C SCXML) ---

// ── SCE Accepted Subset 2.12: typed host-run invoke interface ─────────
/** `sce:request`: the record the host is asked to start `<invoke id="perm">` with (SCE Accepted Subset §2.12). */
data class StatechartHostInvokerPermRequest(
    val scope: String,
    val level: UByte,
)

/** `sce:result`: the record the host completes `<invoke id="perm">` with (SCE Accepted Subset §2.12). */
data class StatechartHostInvokerPermResult(
    val granted: Boolean,
) {
    /** The JSON `done.invoke.perm` carries this record as. */
    fun wire(): String = EventPayload.encode(mapOf("granted" to granted))
}

/**
 * The host side of this document's typed `<invoke type="x-sce-host">`s
 * (SCE Accepted Subset §2.12). Register it with `registerInvokerOfXSceHost`.
 */
interface StatechartHostInvokerXSceHostInvoker {
    /**
     * §scxml-6.4: begin `<invoke id="perm">`. [token] names this start;
     * a host that finishes later hands it back to `completeInvokePerm` (or
     * `completeHostInvoke`). Non-null completes the invocation now.
     */
    fun startPerm(request: StatechartHostInvokerPermRequest, token: Long): StatechartHostInvokerPermResult?

    /** §scxml-6.4: `<invoke id="perm">`'s state exited while the start [token] names was still running. */
    fun cancelPerm(token: Long)
}


class StatechartHostInvokerStateMachine(
    scriptEngine: ScxmlScriptEngine,
) : StateMachineEngine<StatechartHostInvokerState, StatechartHostInvokerEvent>(scriptEngine) {

    // ── §scxml-5.3: read the datamodel this machine is holding ──────────

    /**
     * §scxml-5.3: what the `started` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `started` was assigned a value of another type, or the engine refused.
     */
    fun started(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "started")

    /**
     * §scxml-5.3: what the `started2` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `started2` was assigned a value of another type, or the engine refused.
     */
    fun started2(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "started2")

    /**
     * §scxml-5.3: what the `refused` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `refused` was assigned a value of another type, or the engine refused.
     */
    fun refused(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "refused")

    /**
     * §scxml-5.3: what the `ended` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `ended` was assigned a value of another type, or the engine refused.
     */
    fun ended(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "ended")

    /**
     * §scxml-5.3: what the `entered` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `entered` was assigned a value of another type, or the engine refused.
     */
    fun entered(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "entered")

    /**
     * §scxml-5.3: what the `destination` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `destination` was assigned a value of another type, or the engine refused.
     */
    fun destination(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "destination")

    /**
     * §scxml-5.3: what the `n` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `n` was assigned a value of another type, or the engine refused.
     */
    fun n(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "n")

    /**
     * §scxml-5.3: what the `dropped` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `dropped` was assigned a value of another type, or the engine refused.
     */
    fun dropped(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "dropped")

    /**
     * §scxml-5.3: what the `doneId` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `doneId` was assigned a value of another type, or the engine refused.
     */
    fun doneId(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "doneId")

    /**
     * §scxml-5.3: what the `matched` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `matched` was assigned a value of another type, or the engine refused.
     */
    fun matched(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "matched")

    /**
     * §scxml-5.3: what the `slot` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `slot` was assigned a value of another type, or the engine refused.
     *
     * The value as JSON text, serialised by the engine's own `JSON.stringify`
     * (§scxml-B-2) so the key order is the document's.
     */
    fun slot(): String? =
        com.sce.runtime.DatamodelRead.readJson(scriptEngine, scriptSessionId, "slot")

    /**
     * §scxml-5.3: what the `slotted` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `slotted` was assigned a value of another type, or the engine refused.
     */
    fun slotted(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "slotted")

    /**
     * §scxml-5.3: what the `pinged` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `pinged` was assigned a value of another type, or the engine refused.
     */
    fun pinged(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "pinged")

    /**
     * §scxml-5.3: what the `leaked` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `leaked` was assigned a value of another type, or the engine refused.
     */
    fun leaked(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "leaked")

    /**
     * §scxml-5.3: what the `lost` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `lost` was assigned a value of another type, or the engine refused.
     */
    fun lost(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "lost")

    /**
     * §scxml-5.3: what the `expired` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `expired` was assigned a value of another type, or the engine refused.
     */
    fun expired(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "expired")

    /**
     * §scxml-5.3: what the `finished` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `finished` was assigned a value of another type, or the engine refused.
     */
    fun finished(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "finished")

    /**
     * §scxml-5.3: what the `misdated` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `misdated` was assigned a value of another type, or the engine refused.
     */
    fun misdated(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "misdated")

    /**
     * §scxml-5.3: what the `granted` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `granted` was assigned a value of another type, or the engine refused.
     */
    fun granted(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "granted")

    /**
     * §scxml-5.3: what the `denied` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `denied` was assigned a value of another type, or the engine refused.
     */
    fun denied(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "denied")

    /**
     * §scxml-5.3: what the `unreadable` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `unreadable` was assigned a value of another type, or the engine refused.
     */
    fun unreadable(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "unreadable")

    /**
     * §scxml-5.3: what the `scope` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `scope` was assigned a value of another type, or the engine refused.
     */
    fun scope(): String? =
        com.sce.runtime.DatamodelRead.readString(scriptEngine, scriptSessionId, "scope")

    /**
     * §scxml-5.3: what the `level` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `level` was assigned a value of another type, or the engine refused.
     */
    fun level(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "level")

    /**
     * §scxml-5.3: what the `failed` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `failed` was assigned a value of another type, or the engine refused.
     */
    fun failed(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "failed")

    /**
     * §scxml-5.3: what the `overturned` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `overturned` was assigned a value of another type, or the engine refused.
     */
    fun overturned(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "overturned")

    /**
     * §scxml-5.3: what the `unstarted` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `unstarted` was assigned a value of another type, or the engine refused.
     */
    fun unstarted(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "unstarted")

    /**
     * §scxml-5.3: what the `revived` datamodel variable is holding now.
     *
     * The live value, not the authored one: `<assign>` writes into the
     * session, so a reader frozen at generation time would answer the
     * document's literal for the whole run. `null` means the machine cannot
     * answer — no script engine is set, the session is not initialised yet,
     * `revived` was assigned a value of another type, or the engine refused.
     */
    fun revived(): Long? =
        com.sce.runtime.DatamodelRead.readInt(scriptEngine, scriptSessionId, "revived")

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingDoneInvokePermPayload: StatechartHostInvokerDoneInvokePermPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: StatechartHostInvokerEvent, metadata: EventMetadata) {
        pendingDoneInvokePermPayload = null
        when (val tp = metadata.typedPayload) {
            is StatechartHostInvokerDoneInvokePermPayload -> pendingDoneInvokePermPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == StatechartHostInvokerEvent.Done.Invoke.Perm) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingDoneInvokePermPayload = StatechartHostInvokerDoneInvokePermPayload(fields.boolean("granted"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.


    // SCE Accepted Subset 2.12: registration and typed completion for this
    // document's typed host-run invokes.

    /**
     * Complete `<invoke id="perm">`'s start [token] with its record —
     * `completeHostInvoke` with the record's JSON, so a stale or unknown token is
     * refused the same way (`false`). An owner-thread operation; from another
     * thread, [postCompleteInvokePerm].
     */
    fun completeInvokePerm(token: Long, result: StatechartHostInvokerPermResult): Boolean =
        completeHostInvoke("x-sce-host", "perm", token, result.wire())

    /**
     * [completeInvokePerm] from any thread: the completion is posted to this
     * machine's `inbox`, and its owner applies it with `completeHostInvoke` at
     * its next macrostep boundary, where the token is checked. `true` when the
     * inbox took it.
     */
    fun postCompleteInvokePerm(token: Long, result: StatechartHostInvokerPermResult): Boolean =
        inbox.post(
            com.sce.runtime.InboxInput.HostInvokeEnding(
                sessionId = null,
                processorType = "x-sce-host",
                invokeId = "perm",
                token = token,
                done = true,
                data = result.wire(),
            ),
        )

    /**
     * Register [invoker] as the handler for `type="x-sce-host"`.
     * [fallback] serves the invokes of this type the document does not type.
     */
    fun registerInvokerOfXSceHost(invoker: StatechartHostInvokerXSceHostInvoker, fallback: (HostInvokeEvent) -> HostInvokeResponse?) {
        registerInvoker("x-sce-host") { event ->
            val start = event.start
            val cancel = event.cancel
            if (start != null) {
                when (start.invokeId) {
                    "perm" -> {
                        val typed = StatechartHostInvokerPermRequest(
                            scope = TypedRequest.string(start.params, start.invokeId, "scope"),
                            level = TypedRequest.uint8(start.params, start.invokeId, "level"),
                        )
                        invoker.startPerm(typed, start.token)?.let { HostInvokeResponse(doneData = it.wire()) }
                    }
                    else -> fallback(event)
                }
            } else if (cancel != null) {
                when (cancel.invokeId) {
                    "perm" -> {
                        invoker.cancelPerm(cancel.token)
                        null
                    }
                    else -> fallback(event)
                }
            } else {
                null
            }
        }
    }


    override val initialState: StatechartHostInvokerState = StatechartHostInvokerState.Invoking

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = true

    // The generate manifest's `needs_parent`: what a root-start policy reads.
    override val needsParent: Boolean = false

    // --- Document structure (W3C SCXML 3.2-3.4, 3.10) ---
    //
    // What the runtime's Appendix D procedures (com.sce.runtime.Microstep)
    // read of this document. The tables are built once, in the companion
    // object below, because the structure is a fact about the document and
    // not about a run.

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<StatechartHostInvokerState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StatechartHostInvokerState, HistoryId>> =
            listOf(StateTarget(StatechartHostInvokerState.Invoking))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: done's transition 0, as the microstep reads it.
        val transitionDoneAt0 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Done,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: done's transition 1, as the microstep reads it.
        val transitionDoneAt1 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Done,
            listOf(StateTarget(StatechartHostInvokerState.Invoking)),
            1,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: evaluating's transition 0, as the microstep reads it.
        val transitionEvaluatingAt0 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Evaluating,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: failing's transition 0, as the microstep reads it.
        val transitionFailingAt0 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Failing,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: failing's transition 1, as the microstep reads it.
        val transitionFailingAt1 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Failing,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: invoking's transition 0, as the microstep reads it.
        val transitionInvokingAt0 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Invoking,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: invoking's transition 1, as the microstep reads it.
        val transitionInvokingAt1 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Invoking,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: invoking's transition 2, as the microstep reads it.
        val transitionInvokingAt2 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Invoking,
            emptyList(),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: invoking's transition 3, as the microstep reads it.
        val transitionInvokingAt3 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Invoking,
            listOf(StateTarget(StatechartHostInvokerState.Done)),
            3,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: invoking's transition 4, as the microstep reads it.
        val transitionInvokingAt4 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Invoking,
            listOf(StateTarget(StatechartHostInvokerState.Evaluating)),
            4,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: invoking's transition 5, as the microstep reads it.
        val transitionInvokingAt5 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Invoking,
            listOf(StateTarget(StatechartHostInvokerState.Locating)),
            5,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: invoking's transition 6, as the microstep reads it.
        val transitionInvokingAt6 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Invoking,
            listOf(StateTarget(StatechartHostInvokerState.Timed)),
            6,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: invoking's transition 7, as the microstep reads it.
        val transitionInvokingAt7 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Invoking,
            listOf(StateTarget(StatechartHostInvokerState.Typed)),
            7,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: invoking's transition 8, as the microstep reads it.
        val transitionInvokingAt8 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Invoking,
            listOf(StateTarget(StatechartHostInvokerState.Passing)),
            8,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: invoking's transition 9, as the microstep reads it.
        val transitionInvokingAt9 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Invoking,
            listOf(StateTarget(StatechartHostInvokerState.Failing)),
            9,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: invoking's transition 10, as the microstep reads it.
        val transitionInvokingAt10 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Invoking,
            listOf(StateTarget(StatechartHostInvokerState.Refusing)),
            10,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: locating's transition 0, as the microstep reads it.
        val transitionLocatingAt0 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Locating,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: locating's transition 1, as the microstep reads it.
        val transitionLocatingAt1 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Locating,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: locating's transition 2, as the microstep reads it.
        val transitionLocatingAt2 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Locating,
            emptyList(),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: locating's transition 3, as the microstep reads it.
        val transitionLocatingAt3 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Locating,
            emptyList(),
            3,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: passing's transition 0, as the microstep reads it.
        val transitionPassingAt0 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Passing,
            listOf(StateTarget(StatechartHostInvokerState.Done)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: refusing's transition 0, as the microstep reads it.
        val transitionRefusingAt0 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Refusing,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: refusing's transition 1, as the microstep reads it.
        val transitionRefusingAt1 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Refusing,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: timed's transition 0, as the microstep reads it.
        val transitionTimedAt0 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Timed,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: timed's transition 1, as the microstep reads it.
        val transitionTimedAt1 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Timed,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: timed's transition 2, as the microstep reads it.
        val transitionTimedAt2 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Timed,
            listOf(StateTarget(StatechartHostInvokerState.Done)),
            2,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: timed's transition 3, as the microstep reads it.
        val transitionTimedAt3 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Timed,
            emptyList(),
            3,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: timed's transition 4, as the microstep reads it.
        val transitionTimedAt4 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Timed,
            emptyList(),
            4,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: typed's transition 0, as the microstep reads it.
        val transitionTypedAt0 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Typed,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: typed's transition 1, as the microstep reads it.
        val transitionTypedAt1 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Typed,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: typed's transition 2, as the microstep reads it.
        val transitionTypedAt2 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Typed,
            emptyList(),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: typed's transition 3, as the microstep reads it.
        val transitionTypedAt3 = EnabledTransition<StatechartHostInvokerState, HistoryId>(
            StatechartHostInvokerState.Typed,
            listOf(StateTarget(StatechartHostInvokerState.Typed)),
            3,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StatechartHostInvokerState? = when (stateId) {
        "done" -> StatechartHostInvokerState.Done
        "evaluating" -> StatechartHostInvokerState.Evaluating
        "failing" -> StatechartHostInvokerState.Failing
        "invoking" -> StatechartHostInvokerState.Invoking
        "locating" -> StatechartHostInvokerState.Locating
        "passing" -> StatechartHostInvokerState.Passing
        "refusing" -> StatechartHostInvokerState.Refusing
        "timed" -> StatechartHostInvokerState.Timed
        "typed" -> StatechartHostInvokerState.Typed
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StatechartHostInvokerState): String = when (state) {
        is StatechartHostInvokerState.Done -> "done"
        is StatechartHostInvokerState.Evaluating -> "evaluating"
        is StatechartHostInvokerState.Failing -> "failing"
        is StatechartHostInvokerState.Invoking -> "invoking"
        is StatechartHostInvokerState.Locating -> "locating"
        is StatechartHostInvokerState.Passing -> "passing"
        is StatechartHostInvokerState.Refusing -> "refusing"
        is StatechartHostInvokerState.Timed -> "timed"
        is StatechartHostInvokerState.Typed -> "typed"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StatechartHostInvokerState): Int = when (state) {
        is StatechartHostInvokerState.Done -> 2
        is StatechartHostInvokerState.Evaluating -> 1
        is StatechartHostInvokerState.Failing -> 6
        is StatechartHostInvokerState.Invoking -> 0
        is StatechartHostInvokerState.Locating -> 3
        is StatechartHostInvokerState.Passing -> 8
        is StatechartHostInvokerState.Refusing -> 7
        is StatechartHostInvokerState.Timed -> 4
        is StatechartHostInvokerState.Typed -> 5
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StatechartHostInvokerEvent? = when (name) {
        "again" -> StatechartHostInvokerEvent.Again
        "done.invoke" -> StatechartHostInvokerEvent.Done.Invoke.Self
        "done.invoke.gate" -> StatechartHostInvokerEvent.Done.Invoke.Gate
        "done.invoke.job" -> StatechartHostInvokerEvent.Done.Invoke.Job
        "done.invoke.perm" -> StatechartHostInvokerEvent.Done.Invoke.Perm
        "done.invoke.probe" -> StatechartHostInvokerEvent.Done.Invoke.Probe
        "done.invoke.probe2" -> StatechartHostInvokerEvent.Done.Invoke.Probe2
        "done.invoke.slow" -> StatechartHostInvokerEvent.Done.Invoke.Slow
        "error.execution" -> StatechartHostInvokerEvent.Error.Execution
        "error.invoke" -> StatechartHostInvokerEvent.Error.Invoke.Self
        "error.invoke.job" -> StatechartHostInvokerEvent.Error.Invoke.Job
        "error.invoke.slow" -> StatechartHostInvokerEvent.Error.Invoke.Slow
        "evaluate" -> StatechartHostInvokerEvent.Evaluate
        "fail" -> StatechartHostInvokerEvent.Fail
        "forget" -> StatechartHostInvokerEvent.Forget
        "leak" -> StatechartHostInvokerEvent.Leak
        "leave" -> StatechartHostInvokerEvent.Leave
        "locate" -> StatechartHostInvokerEvent.Locate
        "pass" -> StatechartHostInvokerEvent.Pass
        "ping" -> StatechartHostInvokerEvent.Ping
        "refuse" -> StatechartHostInvokerEvent.Refuse
        "retype" -> StatechartHostInvokerEvent.Retype
        "time" -> StatechartHostInvokerEvent.Time
        "type" -> StatechartHostInvokerEvent.Type
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StatechartHostInvokerEvent): String? = when (event) {
        is StatechartHostInvokerEvent.Again -> "again"
        is StatechartHostInvokerEvent.Done.Invoke.Self -> "done.invoke"
        is StatechartHostInvokerEvent.Done.Invoke.Gate -> "done.invoke.gate"
        is StatechartHostInvokerEvent.Done.Invoke.Job -> "done.invoke.job"
        is StatechartHostInvokerEvent.Done.Invoke.Perm -> "done.invoke.perm"
        is StatechartHostInvokerEvent.Done.Invoke.Probe -> "done.invoke.probe"
        is StatechartHostInvokerEvent.Done.Invoke.Probe2 -> "done.invoke.probe2"
        is StatechartHostInvokerEvent.Done.Invoke.Slow -> "done.invoke.slow"
        is StatechartHostInvokerEvent.Error.Execution -> "error.execution"
        is StatechartHostInvokerEvent.Error.Invoke.Self -> "error.invoke"
        is StatechartHostInvokerEvent.Error.Invoke.Job -> "error.invoke.job"
        is StatechartHostInvokerEvent.Error.Invoke.Slow -> "error.invoke.slow"
        is StatechartHostInvokerEvent.Evaluate -> "evaluate"
        is StatechartHostInvokerEvent.Fail -> "fail"
        is StatechartHostInvokerEvent.Forget -> "forget"
        is StatechartHostInvokerEvent.Leak -> "leak"
        is StatechartHostInvokerEvent.Leave -> "leave"
        is StatechartHostInvokerEvent.Locate -> "locate"
        is StatechartHostInvokerEvent.Pass -> "pass"
        is StatechartHostInvokerEvent.Ping -> "ping"
        is StatechartHostInvokerEvent.Refuse -> "refuse"
        is StatechartHostInvokerEvent.Retype -> "retype"
        is StatechartHostInvokerEvent.Time -> "time"
        is StatechartHostInvokerEvent.Type -> "type"
    }


    // W3C SCXML 6.4: these invokes are run by the host, so their `done.invoke`
    // is accepted only through `completeHostInvoke`.
    override val hostInvokeIds: Set<String> = setOf(
        "probe",
        "probe2",
        "req",
        "req2",
        "req3",
        "done._invoke_0",
        "locating._invoke_1",
        "locating._invoke_2",
        "slow",
        "undated",
        "perm",
        "job",
        "gate",
        "fleeting",
    )



    // --- Script Engine Helpers (W3C SCXML B.1) ---

    // docs/adr/0096: make this machine's script session, the first step of
    // every start (`initialize`, `start`, `enterAt`, and the start of a child
    // this machine is). The runtime's `makeScriptSession` takes the three steps
    // (create the session, which loads the shared library into it, then bind
    // the system variables), releases what a failed step made and answers the
    // failure, which refuses the start with nothing entered; a later start
    // asks for the session again.
    override fun establishScriptSession(): com.sce.runtime.ScriptSessionFailure? {
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        makeScriptSession(
            engine,
            "statechart_host_invoker",
        )?.let { return it }
        return null
    }

    // W3C SCXML 5.3: initialize the datamodel in the session the start
    // established, before any state is entered: the document's <data>, its
    // states' early-bound <data>, then the top-level <script>s, the order of
    // interpret in Appendix D. §scxml-6.4: a value the invoke that started
    // this session handed it under the id of a top-level <data> is that
    // <data>'s initial value, declared in place of its own, so the scripts,
    // the <onentry>s and the conditions of the first macrostep read it; a
    // state's <data> never takes one, and a name no top-level <data> has is
    // not added (docs/adr/0098).
    override fun declareDatamodel() {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")

        declareVariablesPart0(engine, sid)

    }

    @Suppress("UNUSED_PARAMETER")
    private fun declareVariablesPart0(engine: ScxmlScriptEngine, sid: String) {
        // §scxml-6.4: 'started' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "started", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'started' with expr
            try {
                engine.setVariable(sid, "started", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='started'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'started2' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "started2", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'started2' with expr
            try {
                engine.setVariable(sid, "started2", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='started2'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'refused' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "refused", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'refused' with expr
            try {
                engine.setVariable(sid, "refused", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='refused'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'ended' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "ended", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'ended' with expr
            try {
                engine.setVariable(sid, "ended", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='ended'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'entered' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "entered", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'entered' with expr
            try {
                engine.setVariable(sid, "entered", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='entered'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'destination' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "destination", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'destination' with expr
            try {
                engine.setVariable(sid, "destination", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"pane://dyn\"", "'pane://dyn'")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='destination'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'n' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "n", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'n' with expr
            try {
                engine.setVariable(sid, "n", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("7", "7")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='n'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'dropped' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "dropped", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'dropped' with expr
            try {
                engine.setVariable(sid, "dropped", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='dropped'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'doneId' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "doneId", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'doneId' with expr
            try {
                engine.setVariable(sid, "doneId", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"\"", "''")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='doneId'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'matched' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "matched", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'matched' with expr
            try {
                engine.setVariable(sid, "matched", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='matched'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'slot' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "slot", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'slot' with expr
            try {
                engine.setVariable(sid, "slot", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("{[\"id\"] = \"\", [\"sid\"] = \"\"}", "({ id: '', sid: '' })")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='slot'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'slotted' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "slotted", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'slotted' with expr
            try {
                engine.setVariable(sid, "slotted", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='slotted'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'pinged' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "pinged", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'pinged' with expr
            try {
                engine.setVariable(sid, "pinged", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='pinged'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'leaked' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "leaked", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'leaked' with expr
            try {
                engine.setVariable(sid, "leaked", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='leaked'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'lost' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "lost", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'lost' with expr
            try {
                engine.setVariable(sid, "lost", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='lost'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'expired' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "expired", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'expired' with expr
            try {
                engine.setVariable(sid, "expired", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='expired'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'finished' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "finished", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'finished' with expr
            try {
                engine.setVariable(sid, "finished", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='finished'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'misdated' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "misdated", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'misdated' with expr
            try {
                engine.setVariable(sid, "misdated", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='misdated'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'granted' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "granted", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'granted' with expr
            try {
                engine.setVariable(sid, "granted", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='granted'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'denied' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "denied", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'denied' with expr
            try {
                engine.setVariable(sid, "denied", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='denied'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'unreadable' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "unreadable", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'unreadable' with expr
            try {
                engine.setVariable(sid, "unreadable", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='unreadable'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'scope' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "scope", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'scope' with expr
            try {
                engine.setVariable(sid, "scope", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("\"storage\"", "'storage'")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='scope'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'level' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "level", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'level' with expr
            try {
                engine.setVariable(sid, "level", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("2", "2")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='level'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'failed' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "failed", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'failed' with expr
            try {
                engine.setVariable(sid, "failed", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='failed'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'overturned' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "overturned", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'overturned' with expr
            try {
                engine.setVariable(sid, "overturned", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='overturned'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'unstarted' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "unstarted", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'unstarted' with expr
            try {
                engine.setVariable(sid, "unstarted", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='unstarted'> expr failed to evaluate")
            }
        }
        // §scxml-6.4: 'revived' takes a value its invoke handed it, in place of its own
        if (!declareHandedValue(engine, sid, "revived", StatechartHostInvokerEvent.Error.Execution)) {
            // W3C SCXML 5.3: Initialize variable 'revived' with expr
            try {
                engine.setVariable(sid, "revived", engine.evaluateExpr(sid, com.sce.runtime.ScriptSource.lua("0", "0")))
            } catch (e: Exception) {
                raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<data id='revived'> expr failed to evaluate")
            }
        }
    }

    // W3C SCXML 5.9: Guard evaluation with error.execution on failure
    //
    // The guard arrives as a `ScriptSource`, not a `String`: it carries the
    // language its text is in, so a machine generated for a Lua engine hands
    // over Lua the build-time frontend produced and one generated for an
    // ECMAScript engine hands over the author's own text — and the engine is
    // never left to guess which it got. The C++ sibling
    // (`process_transition.jinja2`) takes the same argument for the same
    // reason.
    private fun safeEvaluateGuard(guardExpr: com.sce.runtime.ScriptSource): Boolean =
        evaluateGuardRaising(guardExpr, "a <transition> cond failed to evaluate") ?: false

    // W3C SCXML 5.9.1 + 4.9: an <if> or <elseif> cond, evaluated and reported
    // as a transition guard is. A failure also runs [onFailure]: the <if>
    // still selects on `false`, and is then the element whose processing
    // raised, so its block ends after it.
    @Suppress("unused")
    private inline fun evaluateIfCond(guardExpr: com.sce.runtime.ScriptSource, onFailure: () -> Unit): Boolean {
        val result = evaluateGuardRaising(guardExpr, "an <if> cond failed to evaluate")
        if (result == null) onFailure()
        return result ?: false
    }

    // W3C SCXML 5.9.1: a cond that cannot be evaluated raises error.execution;
    // `null` says so, where a bare `false` could not.
    private fun evaluateGuardRaising(guardExpr: com.sce.runtime.ScriptSource, detail: String): Boolean? {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        return try {
            engine.evaluateCondition(sid, guardExpr)
        } catch (e: Exception) {
            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, detail)
            null
        }
    }

    // W3C SCXML B.2: the value of an inline `<content>` body, serialized
    // for transport.
    //
    // The reading is decided at build time — `source` is already the
    // expression or string literal the clause's ordered readings give —
    // and this evaluates it *here*, at send time, rather than handing the
    // expression to whatever reads `_event.data` later. That distinction
    // is not academic: the two engines this backend runs on disagree
    // about what a data string is. QuickJS tries a JS evaluation before
    // falling back; Rhino goes straight from JSON to the normalized
    // string, so an expression handed to it arrives as its own source
    // text. `JSON.stringify` is what both of them can read back, and it
    // is the same shape the C++ backend transports.
    //
    // The serialization wraps BOTH halves, in each half's own language. A
    // wrapper composed around one of them only would build a `ScriptSource`
    // whose two strings no longer say the same thing, and the diagnostic that
    // reads `source` would name an expression the engine never ran. `JSON` is
    // a §scxml-B-2-9 name both engines carry. The Lua arm reads it where the
    // Lua runtime holds it, `_sce_engine.JSON`, since a document's variable is
    // a Lua global of its id and may be named `JSON`; the ECMAScript arm names
    // it as the author would, and the frontend lowers that to the same table.
    private fun evaluateSendContent(source: com.sce.runtime.ScriptSource): String {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        val serialized = when (source.language) {
            com.sce.runtime.ScriptLanguage.ECMAScript ->
                com.sce.runtime.ScriptSource.ecmascript("JSON.stringify((" + source.source + "))")
            com.sce.runtime.ScriptLanguage.Lua ->
                com.sce.runtime.ScriptSource.lua(
                    "_sce_engine.JSON.stringify((" + source.text + "))",
                    "JSON.stringify((" + source.source + "))",
                )
        }
        return try {
            engine.evaluateExpr(sid, serialized)?.toString() ?: ""
        } catch (e: Exception) {
            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "an expression could not be serialised to JSON")
            ""
        }
    }

    // W3C SCXML 5.3: Assignment via script engine
    //
    // Both halves carry a language: this engine's Lua arm splices the location
    // in front of `=` and runs the result, so a write target written in
    // ECMAScript has to have been lowered too. Same split as
    // `ScxmlScriptEngine.assign`.
    // Returns whether the assignment took place; on failure error.execution is
    // already raised, and the caller ends its block (W3C SCXML 4.9).
    private fun executeAssign(location: com.sce.runtime.ScriptSource, expr: com.sce.runtime.ScriptSource): Boolean {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        return try {
            engine.assign(sid, location, expr)
            true
        } catch (e: Exception) {
            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.ASSIGNMENT_FAILED, "<assign> failed")
            false
        }
    }

    // W3C SCXML 6.2.4 / 6.4.1: write a generated id to an `idlocation`.
    //
    // The location is a location expression, so this is the assignment
    // `executeAssign` makes: lowered, so a member path lands, and one that
    // cannot take the id raises error.execution (W3C SCXML 5.9.2) and answers
    // false for the caller to abandon the element. The id is quoted here, in
    // the location's own language, because an invoke's is a run-time value.
    private fun storeIdInLocation(location: com.sce.runtime.ScriptSource, id: String, element: String): Boolean {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        return try {
            engine.assign(sid, location, com.sce.runtime.ScriptSource.stringLiteral(id, location.language))
            true
        } catch (e: Exception) {
            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "$element idlocation could not take the id")
            false
        }
    }

    // W3C SCXML 5.8: Script block execution
    // Returns whether the script ran; on failure error.execution is already
    // raised, and the caller ends its block (W3C SCXML 4.9).
    private fun executeScriptBlock(script: com.sce.runtime.ScriptSource): Boolean {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        return try {
            engine.executeScript(sid, script)
            true
        } catch (e: Exception) {
            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.SCRIPT_FAILED, "<script> failed to execute")
            false
        }
    }

    // W3C SCXML 5.10: Set _event before event processing
    private fun setCurrentEventInScriptEngine(event: StatechartHostInvokerEvent) {
        assertScriptSession()
        val engine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
        val meta = currentEventMetadata
        // §scxml-5.10: the name the event ARRIVED under, which is longer than its
        // member's when a name the document does not write was matched through a
        // prefix (§scxml-3.12.1).
        val eventName = meta.name.ifEmpty { eventNameOf(event) ?: return }
        // W3C SCXML 5.10.1: C++ classifyEventType — platform events override type
        val effectiveType = when {
            eventName.startsWith("done.") || eventName.startsWith("error.") -> "platform"
            else -> meta.type
        }
        // W3C SCXML 5.10.1 + C.1: `_event.origin` and `_event.origintype` are the
        // reply address the processor that delivered the event wrote where it
        // built it, as one value (docs/adr/0090): the SCXML processor's type and
        // the sender's published `_ioprocessors` location for an event a session
        // sent, a host's own pair for what a host named, the Mesh transport's
        // for a peer. Read here as written, with no conversion. An event no
        // processor stamped — an internal or platform event, a host-posted event
        // or reply that names no party, a BasicHTTP request — has none and is
        // handed over as the empty string, which the binding surfaces as blank
        // (undefined, §scxml-B-2-8): nothing is filled in for it, neither this
        // session's own address nor the SCXML processor's type.
        val eventOrigin = meta.origin
        // §scxml-B-2-8-1: the binding answers which rung the payload got, and
        // that answer used to end here. The ladder decided between a DOM, a
        // value and a space-normalized string, and the decision was dropped —
        // so a payload that announced structure and would not parse reached
        // the document as raw characters, every `_event.data.<field>` read
        // empty, and nothing anywhere could say so.
        //
        // Recorded on the spot rather than returned up: this class extends
        // `StateMachineEngine`, so the frame that binds already holds both the
        // reading and the event it belongs to — which is the pairing the count
        // needs.
        val payloadReading = engine.setCurrentEvent(
            sid,
            com.sce.runtime.SetCurrentEventArgs(
                name = eventName,
                data = meta.data,
                type = effectiveType,
                sendId = meta.sendId,
                origin = eventOrigin?.address ?: "",
                originType = eventOrigin?.processor ?: "",
                invokeId = meta.invokeId
            )
        )
        notePayloadReading(event, payloadReading)
    }



    // W3C SCXML 5.10: bind the event as the `_event` its transitions' guards
    // read — once, before the first guard runs, and not for an eventless
    // selection, which has no event of its own.
    override fun bindCurrentEvent(event: StatechartHostInvokerEvent) {
        setCurrentEventInScriptEngine(event)
    }

    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StatechartHostInvokerState, event: StatechartHostInvokerEvent?): EnabledTransition<StatechartHostInvokerState, HistoryId>? = when (state) {
        is StatechartHostInvokerState.Done -> firstEnabledTransitionOfDone(state, event)
        is StatechartHostInvokerState.Evaluating -> firstEnabledTransitionOfEvaluating(state, event)
        is StatechartHostInvokerState.Failing -> firstEnabledTransitionOfFailing(state, event)
        is StatechartHostInvokerState.Invoking -> firstEnabledTransitionOfInvoking(state, event)
        is StatechartHostInvokerState.Locating -> firstEnabledTransitionOfLocating(state, event)
        is StatechartHostInvokerState.Passing -> firstEnabledTransitionOfPassing(state, event)
        is StatechartHostInvokerState.Refusing -> firstEnabledTransitionOfRefusing(state, event)
        is StatechartHostInvokerState.Timed -> firstEnabledTransitionOfTimed(state, event)
        is StatechartHostInvokerState.Typed -> firstEnabledTransitionOfTyped(state, event)
    }


    // done's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfDone(state: StatechartHostInvokerState, event: StatechartHostInvokerEvent?): EnabledTransition<StatechartHostInvokerState, HistoryId>? = when {
        (event is StatechartHostInvokerEvent.Done.Invoke || event is StatechartHostInvokerEvent.Done.Invoke.Gate || event is StatechartHostInvokerEvent.Done.Invoke.Job || event is StatechartHostInvokerEvent.Done.Invoke.Perm || event is StatechartHostInvokerEvent.Done.Invoke.Probe || event is StatechartHostInvokerEvent.Done.Invoke.Probe2 || event is StatechartHostInvokerEvent.Done.Invoke.Slow) && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.invokeid == doneId)", "_event.invokeid === doneId")) -> TransitionsPart0.transitionDoneAt0
        event is StatechartHostInvokerEvent.Again -> TransitionsPart0.transitionDoneAt1
        else -> null
    }


    // evaluating's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfEvaluating(state: StatechartHostInvokerState, event: StatechartHostInvokerEvent?): EnabledTransition<StatechartHostInvokerState, HistoryId>? = when {
        event is StatechartHostInvokerEvent.Error.Execution -> TransitionsPart0.transitionEvaluatingAt0
        else -> null
    }


    // failing's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfFailing(state: StatechartHostInvokerState, event: StatechartHostInvokerEvent?): EnabledTransition<StatechartHostInvokerState, HistoryId>? = when {
        event is StatechartHostInvokerEvent.Error.Invoke.Job && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("((((_event.invokeid == \"job\") and (_event.data == \"no\")) and (_event.origin == \"host://job\")) and (_event.origintype == \"x-sce-host\"))", "_event.invokeid === 'job' && _event.data === 'no' && _event.origin === 'host://job' && _event.origintype === 'x-sce-host'")) -> TransitionsPart0.transitionFailingAt0
        event is StatechartHostInvokerEvent.Done.Invoke.Job -> TransitionsPart0.transitionFailingAt1
        else -> null
    }


    // invoking's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfInvoking(state: StatechartHostInvokerState, event: StatechartHostInvokerEvent?): EnabledTransition<StatechartHostInvokerState, HistoryId>? = when {
        event is StatechartHostInvokerEvent.Done.Invoke.Probe && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.invokeid == \"probe\")", "_event.invokeid === 'probe'")) -> TransitionsPart0.transitionInvokingAt0
        event is StatechartHostInvokerEvent.Done.Invoke.Probe2 && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.invokeid == \"probe2\")", "_event.invokeid === 'probe2'")) -> TransitionsPart0.transitionInvokingAt1
        event is StatechartHostInvokerEvent.Error.Execution -> TransitionsPart0.transitionInvokingAt2
        event is StatechartHostInvokerEvent.Leave -> TransitionsPart0.transitionInvokingAt3
        event is StatechartHostInvokerEvent.Evaluate -> TransitionsPart0.transitionInvokingAt4
        event is StatechartHostInvokerEvent.Locate -> TransitionsPart0.transitionInvokingAt5
        event is StatechartHostInvokerEvent.Time -> TransitionsPart0.transitionInvokingAt6
        event is StatechartHostInvokerEvent.Type -> TransitionsPart0.transitionInvokingAt7
        event is StatechartHostInvokerEvent.Pass -> TransitionsPart0.transitionInvokingAt8
        event is StatechartHostInvokerEvent.Fail -> TransitionsPart0.transitionInvokingAt9
        event is StatechartHostInvokerEvent.Refuse -> TransitionsPart0.transitionInvokingAt10
        else -> null
    }


    // locating's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfLocating(state: StatechartHostInvokerState, event: StatechartHostInvokerEvent?): EnabledTransition<StatechartHostInvokerState, HistoryId>? = when {
        (event is StatechartHostInvokerEvent.Done.Invoke || event is StatechartHostInvokerEvent.Done.Invoke.Gate || event is StatechartHostInvokerEvent.Done.Invoke.Job || event is StatechartHostInvokerEvent.Done.Invoke.Perm || event is StatechartHostInvokerEvent.Done.Invoke.Probe || event is StatechartHostInvokerEvent.Done.Invoke.Probe2 || event is StatechartHostInvokerEvent.Done.Invoke.Slow) && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.invokeid == slot.id)", "_event.invokeid === slot.id")) -> TransitionsPart0.transitionLocatingAt0
        event is StatechartHostInvokerEvent.Ping -> TransitionsPart0.transitionLocatingAt1
        event is StatechartHostInvokerEvent.Leak -> TransitionsPart0.transitionLocatingAt2
        event is StatechartHostInvokerEvent.Error.Execution -> TransitionsPart0.transitionLocatingAt3
        else -> null
    }


    // passing's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfPassing(state: StatechartHostInvokerState, event: StatechartHostInvokerEvent?): EnabledTransition<StatechartHostInvokerState, HistoryId>? = when {
        event == null -> TransitionsPart0.transitionPassingAt0
        else -> null
    }


    // refusing's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfRefusing(state: StatechartHostInvokerState, event: StatechartHostInvokerEvent?): EnabledTransition<StatechartHostInvokerState, HistoryId>? = when {
        event is StatechartHostInvokerEvent.Error.Execution && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.data.reason == \"NOT_HERE\")", "_event.data.reason === 'NOT_HERE'")) -> TransitionsPart0.transitionRefusingAt0
        event is StatechartHostInvokerEvent.Done.Invoke.Gate -> TransitionsPart0.transitionRefusingAt1
        else -> null
    }


    // timed's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfTimed(state: StatechartHostInvokerState, event: StatechartHostInvokerEvent?): EnabledTransition<StatechartHostInvokerState, HistoryId>? = when {
        event is StatechartHostInvokerEvent.Error.Execution -> TransitionsPart0.transitionTimedAt0
        event is StatechartHostInvokerEvent.Forget -> TransitionsPart0.transitionTimedAt1
        event is StatechartHostInvokerEvent.Leave -> TransitionsPart0.transitionTimedAt2
        event is StatechartHostInvokerEvent.Error.Invoke.Slow && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("((_event.invokeid == \"slow\") and (_event.data == \"deadline\"))", "_event.invokeid === 'slow' && _event.data === 'deadline'")) -> TransitionsPart0.transitionTimedAt3
        event is StatechartHostInvokerEvent.Done.Invoke.Slow && safeEvaluateGuard(com.sce.runtime.ScriptSource.lua("(_event.invokeid == \"slow\")", "_event.invokeid === 'slow'")) -> TransitionsPart0.transitionTimedAt4
        else -> null
    }


    // typed's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfTyped(state: StatechartHostInvokerState, event: StatechartHostInvokerEvent?): EnabledTransition<StatechartHostInvokerState, HistoryId>? = when {
        event is StatechartHostInvokerEvent.Done.Invoke.Perm && pendingDoneInvokePermPayload != null && (pendingDoneInvokePermPayload!!.granted == true) -> TransitionsPart0.transitionTypedAt0
        event is StatechartHostInvokerEvent.Done.Invoke.Perm && pendingDoneInvokePermPayload != null && (pendingDoneInvokePermPayload!!.granted == false) -> TransitionsPart0.transitionTypedAt1
        event is StatechartHostInvokerEvent.Error.Execution -> TransitionsPart0.transitionTypedAt2
        event is StatechartHostInvokerEvent.Retype -> TransitionsPart0.transitionTypedAt3
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: statechart_host_invoker.scxml:133 :: _machine
    override fun onEntry(state: StatechartHostInvokerState, isDefaultEntry: Boolean) {
        when (state) {
            is StatechartHostInvokerState.Done -> onEntryOfDone()
            is StatechartHostInvokerState.Evaluating -> onEntryOfEvaluating()
            is StatechartHostInvokerState.Failing -> onEntryOfFailing()
            is StatechartHostInvokerState.Invoking -> onEntryOfInvoking()
            is StatechartHostInvokerState.Locating -> onEntryOfLocating()
            is StatechartHostInvokerState.Passing -> onEntryOfPassing()
            is StatechartHostInvokerState.Refusing -> onEntryOfRefusing()
            is StatechartHostInvokerState.Timed -> onEntryOfTimed()
            is StatechartHostInvokerState.Typed -> onEntryOfTyped()
        }
    }


    private fun onEntryOfDone() {
                // SCE-MAP: statechart_host_invoker.scxml:221 :: done :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("ended", "ended"), com.sce.runtime.ScriptSource.lua("_scxml_add(ended, 1)", "ended + 1"))) {
                return@run
            }
                }
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "done.${System.identityHashCode(this)}.done._invoke_0"
                    deferInvoke(StatechartHostInvokerState.Done, generatedInvokeId) {
                        // W3C SCXML 6.4.1: what the request says is evaluated
                        // now, when the invocation starts. An attribute that
                        // cannot be evaluated raises error.execution and starts
                        // nothing; a `<param>` that cannot is reported and
                        // dropped (W3C SCXML 5.7.1) while the invocation starts.
                        assertScriptSession()
                        val hostEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val hostSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        // W3C SCXML 6.4.1: the invocation's generated id goes
                        // to `idlocation` when the element is evaluated. It is
                        // the id the host is handed and `done.invoke.<id>`
                        // names, so the document can match on what it stored.
                        // The write is the assignment `<assign>` makes, so a
                        // location that cannot take the id starts nothing.
                        if (!storeIdInLocation(com.sce.runtime.ScriptSource.lua("doneId", "doneId"), "done._invoke_0", "<invoke>")) return@deferInvoke
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "done._invoke_0",
                                src = "",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
    }

    private fun onEntryOfEvaluating() {
                // SCE-MAP: statechart_host_invoker.scxml:205 :: evaluating :: _state_body
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "evaluating.${System.identityHashCode(this)}.req"
                    deferInvoke(StatechartHostInvokerState.Evaluating, generatedInvokeId) {
                        // W3C SCXML 6.4.1: what the request says is evaluated
                        // now, when the invocation starts. An attribute that
                        // cannot be evaluated raises error.execution and starts
                        // nothing; a `<param>` that cannot is reported and
                        // dropped (W3C SCXML 5.7.1) while the invocation starts.
                        assertScriptSession()
                        val hostEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val hostSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val hostInvokeSrc = try {
                            valueToWireString(hostEngine.evaluateExpr(hostSid, com.sce.runtime.ScriptSource.lua("destination", "destination")))
                        } catch (_: Exception) {
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke> srcexpr failed to evaluate")
                            return@deferInvoke
                        }
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        if (!hostEngine.hasVariable(hostSid, "n")) {
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> namelist names 'n', which is not declared")
                            return@deferInvoke
                        }
                        try {
                            val namelistValue = hostEngine.getVariable(hostSid, "n")
                            hostInvokeParams["n"] =
                                (hostInvokeParams["n"] ?: emptyList()) + valueToWireString(namelistValue)
                            putParam(hostInvokePayload, "n", namelistValue)
                        } catch (_: Exception) {
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.LOCATION_INVALID, "<invoke> namelist entry 'n' failed to evaluate")
                            return@deferInvoke
                        }
                        hostInvokeParams["twice"] =
                            (hostInvokeParams["twice"] ?: emptyList()) + "a"
                        putParam(hostInvokePayload, "twice", "a")
                        try {
                            // The param crosses as text, and `toString()` is the platform's
                            // spelling of the value; this is the document's.
                            val v = hostEngine.evaluateExpr(hostSid, com.sce.runtime.ScriptSource.lua("_scxml_add(n, 1)", "n + 1"))
                            hostInvokeParams["twice"] =
                                (hostInvokeParams["twice"] ?: emptyList()) + valueToWireString(v)
                            putParam(hostInvokePayload, "twice", v)
                        } catch (_: Exception) {
                            // W3C SCXML 5.7.1: report the failure and omit the name and the
                            // value — the act still happens, without a field the document
                            // could not produce.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke> <param name='twice'> expr failed to evaluate")
                        }
                        try {
                            // The param crosses as text, and `toString()` is the platform's
                            // spelling of the value; this is the document's.
                            val v = hostEngine.evaluateExpr(hostSid, com.sce.runtime.ScriptSource.lua("n.nope.deeper", "n.nope.deeper"))
                            hostInvokeParams["bad"] =
                                (hostInvokeParams["bad"] ?: emptyList()) + valueToWireString(v)
                            putParam(hostInvokePayload, "bad", v)
                        } catch (_: Exception) {
                            // W3C SCXML 5.7.1: report the failure and omit the name and the
                            // value — the act still happens, without a field the document
                            // could not produce.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke> <param name='bad'> expr failed to evaluate")
                        }
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "req",
                                src = hostInvokeSrc,
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "evaluating.${System.identityHashCode(this)}.req2"
                    deferInvoke(StatechartHostInvokerState.Evaluating, generatedInvokeId) {
                        // W3C SCXML 6.4.1: what the request says is evaluated
                        // now, when the invocation starts. An attribute that
                        // cannot be evaluated raises error.execution and starts
                        // nothing; a `<param>` that cannot is reported and
                        // dropped (W3C SCXML 5.7.1) while the invocation starts.
                        assertScriptSession()
                        val hostEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val hostSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val hostInvokeContent = try {
                            valueToWireString(hostEngine.evaluateExpr(hostSid, com.sce.runtime.ScriptSource.lua("(\"body:\" .. _scxml_tostring(n))", "'body:' + n")))
                        } catch (_: Exception) {
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke> contentexpr failed to evaluate")
                            return@deferInvoke
                        }
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "req2",
                                src = "",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = hostInvokeContent                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "evaluating.${System.identityHashCode(this)}.req3"
                    deferInvoke(StatechartHostInvokerState.Evaluating, generatedInvokeId) {
                        // W3C SCXML 6.4.1: what the request says is evaluated
                        // now, when the invocation starts. An attribute that
                        // cannot be evaluated raises error.execution and starts
                        // nothing; a `<param>` that cannot is reported and
                        // dropped (W3C SCXML 5.7.1) while the invocation starts.
                        assertScriptSession()
                        val hostEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val hostSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val hostInvokeSrc = try {
                            valueToWireString(hostEngine.evaluateExpr(hostSid, com.sce.runtime.ScriptSource.lua("n.nope.deeper", "n.nope.deeper")))
                        } catch (_: Exception) {
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke> srcexpr failed to evaluate")
                            return@deferInvoke
                        }
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "req3",
                                src = hostInvokeSrc,
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
    }

    private fun onEntryOfFailing() {
                // SCE-MAP: statechart_host_invoker.scxml:307 :: failing :: _state_body
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "failing.${System.identityHashCode(this)}.job"
                    deferInvoke(StatechartHostInvokerState.Failing, generatedInvokeId) {
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "job",
                                src = "",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
    }

    private fun onEntryOfInvoking() {
                // SCE-MAP: statechart_host_invoker.scxml:174 :: invoking :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("entered", "entered"), com.sce.runtime.ScriptSource.lua("_scxml_add(entered, 1)", "entered + 1"))) {
                return@run
            }
                }
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "invoking.${System.identityHashCode(this)}.probe"
                    deferInvoke(StatechartHostInvokerState.Invoking, generatedInvokeId) {
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        hostInvokeParams["within"] =
                            (hostInvokeParams["within"] ?: emptyList()) + "2500"
                        putParam(hostInvokePayload, "within", "2500")
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "probe",
                                src = "pane://turn",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "invoking.${System.identityHashCode(this)}.probe2"
                    deferInvoke(StatechartHostInvokerState.Invoking, generatedInvokeId) {
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "probe2",
                                src = "pane://other",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
    }

    private fun onEntryOfLocating() {
                // SCE-MAP: statechart_host_invoker.scxml:232 :: locating :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {


            if (run send@{
            // W3C SCXML 6.2.4: the id the document is handed is generated now, one
            // per execution of the element.
            val sendIdGenerated: String = nextAutoSendId()
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // W3C SCXML 6.2.4: the send id goes to `idlocation` first, so it is
            // there even when a later argument fails (test183, test332),
            // through the assignment `<assign>` makes — the location is lowered,
            // so a member path lands. A location that cannot take the id is an
            // argument that cannot be evaluated (W3C SCXML 5.9.2).
            if (!storeIdInLocation(com.sce.runtime.ScriptSource.lua("slot.sid", "slot.sid"), sendIdGenerated, "<send>")) return@send true
            val sendData = ""
            // W3C SCXML 6.2: send to this session's external queue
            send(StatechartHostInvokerEvent.Ping, EventMetadata.sentBy(sessionId, sendId = sendIdGenerated, data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)


            if (run send@{
            // W3C SCXML 6.2.4: the id the document is handed is generated now, one
            // per execution of the element.
            val sendIdGenerated: String = nextAutoSendId()
            assertScriptSession()
            val argEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
            val argSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
            // W3C SCXML 6.2.4: the send id goes to `idlocation` first, so it is
            // there even when a later argument fails (test183, test332),
            // through the assignment `<assign>` makes — the location is lowered,
            // so a member path lands. A location that cannot take the id is an
            // argument that cannot be evaluated (W3C SCXML 5.9.2).
            if (!storeIdInLocation(com.sce.runtime.ScriptSource.lua("n.nope.deeper", "n.nope.deeper"), sendIdGenerated, "<send>")) return@send true
            val sendData = ""
            // W3C SCXML 6.2: send to this session's external queue
            send(StatechartHostInvokerEvent.Leak, EventMetadata.sentBy(sessionId, sendId = sendIdGenerated, data = sendData))
            false
            }) {
                // W3C SCXML 4.9: an error raised while this element was
                // processed ends the block.
                return@run
            } // end of run send@ (W3C SCXML 6.2: a discarded message)
                }
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "locating.${System.identityHashCode(this)}.locating._invoke_1"
                    deferInvoke(StatechartHostInvokerState.Locating, generatedInvokeId) {
                        // W3C SCXML 6.4.1: what the request says is evaluated
                        // now, when the invocation starts. An attribute that
                        // cannot be evaluated raises error.execution and starts
                        // nothing; a `<param>` that cannot is reported and
                        // dropped (W3C SCXML 5.7.1) while the invocation starts.
                        assertScriptSession()
                        val hostEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val hostSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        // W3C SCXML 6.4.1: the invocation's generated id goes
                        // to `idlocation` when the element is evaluated. It is
                        // the id the host is handed and `done.invoke.<id>`
                        // names, so the document can match on what it stored.
                        // The write is the assignment `<assign>` makes, so a
                        // location that cannot take the id starts nothing.
                        if (!storeIdInLocation(com.sce.runtime.ScriptSource.lua("slot.id", "slot.id"), "locating._invoke_1", "<invoke>")) return@deferInvoke
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "locating._invoke_1",
                                src = "",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "locating.${System.identityHashCode(this)}.locating._invoke_2"
                    deferInvoke(StatechartHostInvokerState.Locating, generatedInvokeId) {
                        // W3C SCXML 6.4.1: what the request says is evaluated
                        // now, when the invocation starts. An attribute that
                        // cannot be evaluated raises error.execution and starts
                        // nothing; a `<param>` that cannot is reported and
                        // dropped (W3C SCXML 5.7.1) while the invocation starts.
                        assertScriptSession()
                        val hostEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val hostSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        // W3C SCXML 6.4.1: the invocation's generated id goes
                        // to `idlocation` when the element is evaluated. It is
                        // the id the host is handed and `done.invoke.<id>`
                        // names, so the document can match on what it stored.
                        // The write is the assignment `<assign>` makes, so a
                        // location that cannot take the id starts nothing.
                        if (!storeIdInLocation(com.sce.runtime.ScriptSource.lua("n.nope.deeper", "n.nope.deeper"), "locating._invoke_2", "<invoke>")) return@deferInvoke
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "locating._invoke_2",
                                src = "",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
    }

    private fun onEntryOfPassing() {
                // SCE-MAP: statechart_host_invoker.scxml:328 :: passing :: _state_body
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "passing.${System.identityHashCode(this)}.fleeting"
                    deferInvoke(StatechartHostInvokerState.Passing, generatedInvokeId) {
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "fleeting",
                                src = "",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
    }

    private fun onEntryOfRefusing() {
                // SCE-MAP: statechart_host_invoker.scxml:318 :: refusing :: _state_body
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "refusing.${System.identityHashCode(this)}.gate"
                    deferInvoke(StatechartHostInvokerState.Refusing, generatedInvokeId) {
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "gate",
                                src = "",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
    }

    private fun onEntryOfTimed() {
                // SCE-MAP: statechart_host_invoker.scxml:254 :: timed :: _state_body
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "timed.${System.identityHashCode(this)}.slow"
                    deferInvoke(StatechartHostInvokerState.Timed, generatedInvokeId) {
                        // W3C SCXML 6.4.1: what the request says is evaluated
                        // now, when the invocation starts. An attribute that
                        // cannot be evaluated raises error.execution and starts
                        // nothing; a `<param>` that cannot is reported and
                        // dropped (W3C SCXML 5.7.1) while the invocation starts.
                        assertScriptSession()
                        val hostEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val hostSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        try {
                            // The param crosses as text, and `toString()` is the platform's
                            // spelling of the value; this is the document's.
                            val v = hostEngine.evaluateExpr(hostSid, com.sce.runtime.ScriptSource.lua("50", "50"))
                            hostInvokeParams["_sce_deadline_ms"] =
                                (hostInvokeParams["_sce_deadline_ms"] ?: emptyList()) + valueToWireString(v)
                            putParam(hostInvokePayload, "_sce_deadline_ms", v)
                        } catch (_: Exception) {
                            // W3C SCXML 5.7.1: report the failure and omit the name and the
                            // value — the act still happens, without a field the document
                            // could not produce.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke> <param name='_sce_deadline_ms'> expr failed to evaluate")
                        }
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "slow",
                                src = "",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "timed.${System.identityHashCode(this)}.undated"
                    deferInvoke(StatechartHostInvokerState.Timed, generatedInvokeId) {
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        hostInvokeParams["_sce_deadline_ms"] =
                            (hostInvokeParams["_sce_deadline_ms"] ?: emptyList()) + "soon"
                        putParam(hostInvokePayload, "_sce_deadline_ms", "soon")
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "undated",
                                src = "",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
    }

    private fun onEntryOfTyped() {
                // SCE-MAP: statechart_host_invoker.scxml:288 :: typed :: _state_body
                // W3C SCXML 6.4.1: the host declared this `type`, so the
                // deferred closure STARTS the invocation rather than refusing
                // it. Deferred like its sibling so §scxml-6.4 ordering holds —
                // an invoke runs at macrostep end — and so a state that exits
                // first never starts it at all.
                //
                // The id handed to the host is the DOCUMENT's, not the
                // per-instance one the pending queue carries:
                // `done.invoke.<id>` is the name the author wrote a transition
                // for, so it is the name the host must answer on.
                run {
                    val generatedInvokeId = "typed.${System.identityHashCode(this)}.perm"
                    deferInvoke(StatechartHostInvokerState.Typed, generatedInvokeId) {
                        // W3C SCXML 6.4.1: what the request says is evaluated
                        // now, when the invocation starts. An attribute that
                        // cannot be evaluated raises error.execution and starts
                        // nothing; a `<param>` that cannot is reported and
                        // dropped (W3C SCXML 5.7.1) while the invocation starts.
                        assertScriptSession()
                        val hostEngine = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                        val hostSid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                        val hostInvokeParams = mutableMapOf<String, List<String>>()
                        // The same pairs as the data model holds them, for the
                        // request's eventData: one evaluation, read as text for
                        // params and typed for the JSON.
                        val hostInvokePayload = mutableMapOf<String, Any?>()
                        // SCE Accepted Subset 2.12: `sce:request` makes the
                        // params a record, so each value is held to its field
                        // here, where the invocation starts; one that cannot
                        // be evaluated or does not fit starts nothing.
                        try {
                            val v = hostEngine.evaluateExpr(hostSid, com.sce.runtime.ScriptSource.lua("scope", "scope"))
                            hostInvokeParams["scope"] =
                                (hostInvokeParams["scope"] ?: emptyList()) +
                                    TypedRequest.wire(v, "scope", TypedRequest.FieldType.STRING, ::valueToWireString)
                            putParam(hostInvokePayload, "scope", v)
                        } catch (refusal: Exception) {
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PARAM_UNFIT, "<invoke> <param name='scope'> cannot be its request field: ${refusal.message}")
                            return@deferInvoke
                        }
                        try {
                            val v = hostEngine.evaluateExpr(hostSid, com.sce.runtime.ScriptSource.lua("level", "level"))
                            hostInvokeParams["level"] =
                                (hostInvokeParams["level"] ?: emptyList()) +
                                    TypedRequest.wire(v, "level", TypedRequest.FieldType.UINT8, ::valueToWireString)
                            putParam(hostInvokePayload, "level", v)
                        } catch (refusal: Exception) {
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PARAM_UNFIT, "<invoke> <param name='level'> cannot be its request field: ${refusal.message}")
                            return@deferInvoke
                        }
                        val started = performHostInvoke(
                            HostInvokeRequest(
                                processorType = "x-sce-host",
                                invokeId = "perm",
                                src = "",
                                params = hostInvokeParams,
                                eventData = if (hostInvokePayload.isEmpty()) "" else buildJsonFromParams(hostInvokePayload),
                                content = ""                            )
                        )
                        if (!started) {
                            // W3C SCXML 6.4.1: declared but no invoker
                            // registered. The document asked for a process to
                            // be run and none was, which is the same fact as
                            // an unsupported type — so the same event, rather
                            // than a silence that reads as started.
                            raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.PROCESSOR_UNREGISTERED, "<invoke> names an invoker the host declared but never registered")
                        }
                    }
                }
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: statechart_host_invoker.scxml:133 :: _machine
    override fun onExit(state: StatechartHostInvokerState) {
        when (state) {
            is StatechartHostInvokerState.Done -> onExitOfDone()
            is StatechartHostInvokerState.Evaluating -> onExitOfEvaluating()
            is StatechartHostInvokerState.Failing -> onExitOfFailing()
            is StatechartHostInvokerState.Invoking -> onExitOfInvoking()
            is StatechartHostInvokerState.Locating -> onExitOfLocating()
            is StatechartHostInvokerState.Passing -> onExitOfPassing()
            is StatechartHostInvokerState.Refusing -> onExitOfRefusing()
            is StatechartHostInvokerState.Timed -> onExitOfTimed()
            is StatechartHostInvokerState.Typed -> onExitOfTyped()
        }
    }


    private fun onExitOfDone() {
                // SCE-MAP: statechart_host_invoker.scxml:221 :: done :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StatechartHostInvokerState.Done)
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "done._invoke_0")
    }

    private fun onExitOfEvaluating() {
                // SCE-MAP: statechart_host_invoker.scxml:205 :: evaluating :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StatechartHostInvokerState.Evaluating)
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "req")
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "req2")
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "req3")
    }

    private fun onExitOfFailing() {
                // SCE-MAP: statechart_host_invoker.scxml:307 :: failing :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StatechartHostInvokerState.Failing)
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "job")
    }

    private fun onExitOfInvoking() {
                // SCE-MAP: statechart_host_invoker.scxml:174 :: invoking :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StatechartHostInvokerState.Invoking)
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "probe")
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "probe2")
    }

    private fun onExitOfLocating() {
                // SCE-MAP: statechart_host_invoker.scxml:232 :: locating :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StatechartHostInvokerState.Locating)
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "locating._invoke_1")
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "locating._invoke_2")
    }

    private fun onExitOfPassing() {
                // SCE-MAP: statechart_host_invoker.scxml:328 :: passing :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StatechartHostInvokerState.Passing)
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "fleeting")
    }

    private fun onExitOfRefusing() {
                // SCE-MAP: statechart_host_invoker.scxml:318 :: refusing :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StatechartHostInvokerState.Refusing)
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "gate")
    }

    private fun onExitOfTimed() {
                // SCE-MAP: statechart_host_invoker.scxml:254 :: timed :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StatechartHostInvokerState.Timed)
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "slow")
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "undated")
    }

    private fun onExitOfTyped() {
                // SCE-MAP: statechart_host_invoker.scxml:288 :: typed :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StatechartHostInvokerState.Typed)
                // W3C SCXML 6.4: the host's invocation ends with the state
                // that started it. Unconditional here: the engine knows
                // whether this one ever started and stays silent when it did
                // not, so the emitted chain needs no bookkeeping of its own.
                cancelHostInvoke("x-sce-host", "perm")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: statechart_host_invoker.scxml:133 :: _machine
    override fun executeTransitionContent(source: StatechartHostInvokerState, transitionIndex: Int) {
        when (source) {
            is StatechartHostInvokerState.Done -> transitionContentOfDone(transitionIndex)
            is StatechartHostInvokerState.Evaluating -> transitionContentOfEvaluating(transitionIndex)
            is StatechartHostInvokerState.Failing -> transitionContentOfFailing(transitionIndex)
            is StatechartHostInvokerState.Invoking -> transitionContentOfInvoking(transitionIndex)
            is StatechartHostInvokerState.Locating -> transitionContentOfLocating(transitionIndex)
            is StatechartHostInvokerState.Refusing -> transitionContentOfRefusing(transitionIndex)
            is StatechartHostInvokerState.Timed -> transitionContentOfTimed(transitionIndex)
            is StatechartHostInvokerState.Typed -> transitionContentOfTyped(transitionIndex)
            else -> {}
        }
    }


    // The content of `done`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfDone(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfDoneAt0()
            else -> {}
        }
    }


    private fun transitionContentOfDoneAt0() {
                // SCE-MAP: statechart_host_invoker.scxml:226 :: done :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("matched", "matched"), com.sce.runtime.ScriptSource.lua("_scxml_add(matched, 1)", "matched + 1"))) {
                return
            }
    }

    // The content of `evaluating`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfEvaluating(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfEvaluatingAt0()
            else -> {}
        }
    }


    private fun transitionContentOfEvaluatingAt0() {
                // SCE-MAP: statechart_host_invoker.scxml:216 :: evaluating :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("dropped", "dropped"), com.sce.runtime.ScriptSource.lua("_scxml_add(dropped, 1)", "dropped + 1"))) {
                return
            }
    }

    // The content of `failing`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfFailing(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfFailingAt0()
            1 -> transitionContentOfFailingAt1()
            else -> {}
        }
    }


    private fun transitionContentOfFailingAt0() {
                // SCE-MAP: statechart_host_invoker.scxml:309 :: failing :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("failed", "failed"), com.sce.runtime.ScriptSource.lua("_scxml_add(failed, 1)", "failed + 1"))) {
                return
            }
    }

    private fun transitionContentOfFailingAt1() {
                // SCE-MAP: statechart_host_invoker.scxml:313 :: failing :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("overturned", "overturned"), com.sce.runtime.ScriptSource.lua("_scxml_add(overturned, 1)", "overturned + 1"))) {
                return
            }
    }

    // The content of `invoking`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfInvoking(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfInvokingAt0()
            1 -> transitionContentOfInvokingAt1()
            2 -> transitionContentOfInvokingAt2()
            else -> {}
        }
    }


    private fun transitionContentOfInvokingAt0() {
                // SCE-MAP: statechart_host_invoker.scxml:184 :: invoking :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("started", "started"), com.sce.runtime.ScriptSource.lua("_scxml_add(started, 1)", "started + 1"))) {
                return
            }
    }

    private fun transitionContentOfInvokingAt1() {
                // SCE-MAP: statechart_host_invoker.scxml:187 :: invoking :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("started2", "started2"), com.sce.runtime.ScriptSource.lua("_scxml_add(started2, 1)", "started2 + 1"))) {
                return
            }
    }

    private fun transitionContentOfInvokingAt2() {
                // SCE-MAP: statechart_host_invoker.scxml:190 :: invoking :: _transition_2


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("refused", "refused"), com.sce.runtime.ScriptSource.lua("_scxml_add(refused, 1)", "refused + 1"))) {
                return
            }
    }

    // The content of `locating`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfLocating(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfLocatingAt0()
            1 -> transitionContentOfLocatingAt1()
            2 -> transitionContentOfLocatingAt2()
            3 -> transitionContentOfLocatingAt3()
            else -> {}
        }
    }


    private fun transitionContentOfLocatingAt0() {
                // SCE-MAP: statechart_host_invoker.scxml:240 :: locating :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("slotted", "slotted"), com.sce.runtime.ScriptSource.lua("_scxml_add(slotted, 1)", "slotted + 1"))) {
                return
            }
    }

    private fun transitionContentOfLocatingAt1() {
                // SCE-MAP: statechart_host_invoker.scxml:243 :: locating :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("pinged", "pinged"), com.sce.runtime.ScriptSource.lua("_scxml_add(pinged, 1)", "pinged + 1"))) {
                return
            }
    }

    private fun transitionContentOfLocatingAt2() {
                // SCE-MAP: statechart_host_invoker.scxml:246 :: locating :: _transition_2


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("leaked", "leaked"), com.sce.runtime.ScriptSource.lua("_scxml_add(leaked, 1)", "leaked + 1"))) {
                return
            }
    }

    private fun transitionContentOfLocatingAt3() {
                // SCE-MAP: statechart_host_invoker.scxml:249 :: locating :: _transition_3


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("lost", "lost"), com.sce.runtime.ScriptSource.lua("_scxml_add(lost, 1)", "lost + 1"))) {
                return
            }
    }

    // The content of `refusing`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfRefusing(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfRefusingAt0()
            1 -> transitionContentOfRefusingAt1()
            else -> {}
        }
    }


    private fun transitionContentOfRefusingAt0() {
                // SCE-MAP: statechart_host_invoker.scxml:320 :: refusing :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("unstarted", "unstarted"), com.sce.runtime.ScriptSource.lua("_scxml_add(unstarted, 1)", "unstarted + 1"))) {
                return
            }
    }

    private fun transitionContentOfRefusingAt1() {
                // SCE-MAP: statechart_host_invoker.scxml:323 :: refusing :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("revived", "revived"), com.sce.runtime.ScriptSource.lua("_scxml_add(revived, 1)", "revived + 1"))) {
                return
            }
    }

    // The content of `timed`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfTimed(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfTimedAt0()
            1 -> transitionContentOfTimedAt1()
            3 -> transitionContentOfTimedAt3()
            4 -> transitionContentOfTimedAt4()
            else -> {}
        }
    }


    private fun transitionContentOfTimedAt0() {
                // SCE-MAP: statechart_host_invoker.scxml:261 :: timed :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("misdated", "misdated"), com.sce.runtime.ScriptSource.lua("_scxml_add(misdated, 1)", "misdated + 1"))) {
                return
            }
    }

    private fun transitionContentOfTimedAt1() {
                // SCE-MAP: statechart_host_invoker.scxml:267 :: timed :: _transition_1


            // W3C SCXML 6.3: Dynamic sendid evaluation (test210). A sendidexpr
            // that fails raises error.execution (W3C SCXML 5.9), and the error
            // ends the block (W3C SCXML 4.9).
            if (run cancel@{
                assertScriptSession()
                val engineCancel = scriptEngine ?: error("scriptEngine is required (codegen invariant: needs_script_engine == true)")
                val sidCancel = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")
                try {
                    val v = engineCancel.evaluateExpr(sidCancel, com.sce.runtime.ScriptSource.lua("\"\"", "''"))
                    val sendidToCancel = v?.toString() ?: ""
                    if (sendidToCancel.isNotEmpty()) cancelSend(sendidToCancel)
                    false
                } catch (_: Exception) {
                    raisePlatformError(StatechartHostInvokerEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<cancel> sendidexpr failed to evaluate")
                    true
                }
            }) {
                return
            }
    }

    private fun transitionContentOfTimedAt3() {
                // SCE-MAP: statechart_host_invoker.scxml:274 :: timed :: _transition_3


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("expired", "expired"), com.sce.runtime.ScriptSource.lua("_scxml_add(expired, 1)", "expired + 1"))) {
                return
            }
    }

    private fun transitionContentOfTimedAt4() {
                // SCE-MAP: statechart_host_invoker.scxml:278 :: timed :: _transition_4


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("finished", "finished"), com.sce.runtime.ScriptSource.lua("_scxml_add(finished, 1)", "finished + 1"))) {
                return
            }
    }

    // The content of `typed`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfTyped(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfTypedAt0()
            1 -> transitionContentOfTypedAt1()
            2 -> transitionContentOfTypedAt2()
            3 -> transitionContentOfTypedAt3()
            else -> {}
        }
    }


    private fun transitionContentOfTypedAt0() {
                // SCE-MAP: statechart_host_invoker.scxml:293 :: typed :: _transition_0


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("granted", "granted"), com.sce.runtime.ScriptSource.lua("_scxml_add(granted, 1)", "granted + 1"))) {
                return
            }
    }

    private fun transitionContentOfTypedAt1() {
                // SCE-MAP: statechart_host_invoker.scxml:296 :: typed :: _transition_1


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("denied", "denied"), com.sce.runtime.ScriptSource.lua("_scxml_add(denied, 1)", "denied + 1"))) {
                return
            }
    }

    private fun transitionContentOfTypedAt2() {
                // SCE-MAP: statechart_host_invoker.scxml:299 :: typed :: _transition_2


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("unreadable", "unreadable"), com.sce.runtime.ScriptSource.lua("_scxml_add(unreadable, 1)", "unreadable + 1"))) {
                return
            }
    }

    private fun transitionContentOfTypedAt3() {
                // SCE-MAP: statechart_host_invoker.scxml:302 :: typed :: _transition_3


            if (!executeAssign(com.sce.runtime.ScriptSource.lua("level", "level"), com.sce.runtime.ScriptSource.lua("\"high\"", "'high'"))) {
                return
            }
    }
}
