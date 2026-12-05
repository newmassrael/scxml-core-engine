// SCE-GENERATED — DO NOT EDIT
// source-hash: 2e52de9c39e7c50e5ff37f92efa038f9006c83c79fa9a9ff3aee87e8c19271fd
// source: static_invoke_string.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_invoke_string.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_invoke_string.scxml:23 :: _machine

package com.sce.integration.static_datamodel.static_invoke_string

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticInvokeStringState : State {
    data object Running : StaticInvokeStringState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticInvokeStringEvent : Event {
    sealed interface Done : StaticInvokeStringEvent {
        sealed interface Invoke : Done {
            data object Self : Invoke
            data object Fits : Invoke
            data object Over : Invoke
            data object Wide : Invoke
        }
    }
    sealed interface Error : StaticInvokeStringEvent {
        data object Execution : Error
    }
}
// --- State Machine (W3C SCXML) ---

class StaticInvokeStringStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticInvokeStringState, StaticInvokeStringEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `lengthy` datamodel variable, the machine's own. */
    private var vLengthy: String = "abcdefgh"
    /** W3C SCXML 5.2: the `completed` datamodel variable, published (`sce:direction="out"`). */
    private var vCompleted: UInt = 0.toUInt()

    /** What the published `completed` holds. */
    val completed: UInt get() = vCompleted
    /** W3C SCXML 5.2: the `errors` datamodel variable, published (`sce:direction="out"`). */
    private var vErrors: UInt = 0.toUInt()

    /** What the published `errors` holds. */
    val errors: UInt get() = vErrors

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var lengthy: String? = null
        var completed: UInt? = null
        var errors: UInt? = null
    }

    /**
     * §scxml-6.4: give this machine the values [params] carries, each as the
     * initial value of its variable in place of the one its `<data>` gives, so
     * that a variable declared after it whose initial value reads it reads the
     * handed value (docs/adr/0098). Called before [initialize].
     */
    fun acceptParams(params: InvokeParams) {
        acceptParamsPart0(params)
    }

    @Suppress("UNUSED_PARAMETER")
    private fun acceptParamsPart0(params: InvokeParams) {
        vLengthy = params.lengthy ?: ("abcdefgh")
        vCompleted = params.completed ?: (0.toUInt())
        vErrors = params.errors ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val completed: UInt,
        val errors: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticInvokeStringState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        completed = vCompleted,
        errors = vErrors,
    )

    private val _snapshot = kotlinx.coroutines.flow.MutableStateFlow(
        Snapshot(emptySet(), currentData(), false)
    )

    /**
     * The machine as the host sees it: one [Snapshot] per completed macrostep
     * (W3C SCXML Appendix D), never a state between two microsteps.
     *
     * Compose integration: `val s by sm.snapshot.collectAsState()`
     */
    val snapshot: kotlinx.coroutines.flow.StateFlow<Snapshot>
        get() = _snapshot

    override fun onMacrostepComplete(truncated: Boolean) {
        _snapshot.value = Snapshot(activeConfiguration, currentData(), truncated)
    }

    // ── SCE Accepted Subset §2.15: saving this machine, restoring it ─────────

    /**
     * What a saved state of this document is bound to: a state saved from a
     * document that renamed, re-typed or moved a state or a variable is
     * refused, one saved before a guard or an action changed is not, and one
     * saved at an earlier revision of a record schema is read with each field a
     * later revision added at its default.
     */
    val savedShape: SavedShape = SavedShape(
        first = "e9a22043aaf9b92bc7cb8f09f41bafcbd0cab178ab3d26e9e39d7ab73b453106",
        revised = "17ae5c17673c1da8161a1df07e130299c5c8d02e0e338535b2beac1b311a3116",
        format2First = "e9a22043aaf9b92bc7cb8f09f41bafcbd0cab178ab3d26e9e39d7ab73b453106",
        format2Revised = "17ae5c17673c1da8161a1df07e130299c5c8d02e0e338535b2beac1b311a3116",
        records = listOf(
        ),
        enums = listOf(
        ),
    )

    /**
     * This machine's whole state at the macrostep boundary it stands at —
     * every variable, the machine's own included, and where it stands — as
     * the `sce-saved-state` document every backend reads ([SavedState.toJson]).
     * Each delayed `<send>` still waiting is written as the moment it comes due
     * on the wall clock whose reading now is [wallNowMs], in milliseconds since
     * the Unix epoch.
     *
     * @throws StateRefusal for a machine that is not running, or whose last
     *   macrostep stopped at the microstep ceiling.
     */
    fun save(wallNowMs: Long): SavedState = savedState(savedShape, savedVariables(), wallNowMs)

    /**
     * Each `<data>` by its id with its value in the saved form, in declaration
     * order: what a saved state holds of the variables, and what a run trace says
     * of them once a step is over (docs/adr/0156, D17).
     */
    private fun savedVariables(): LinkedHashMap<String, Any?> {
        val variables = LinkedHashMap<String, Any?>()
        saveVariablesPart0(variables)
        return variables
    }

    override fun traceDatamodel(): String? = Json.write(savedVariables())

    private fun saveVariablesPart0(variables: MutableMap<String, Any?>) {
        variables += "lengthy" to SavedValues.of(vLengthy)
        variables += "completed" to SavedValues.of(vCompleted)
        variables += "errors" to SavedValues.of(vErrors)
    }

    /** [save] at the host's wall clock now. */
    fun save(): SavedState = save(SavedState.wallClockMs())

    /**
     * Stand this machine where [saved] left one, in place of [initialize]: no
     * `<onentry>` runs and no `<data>` is evaluated, since the saved run
     * already did both. Every value is read before any is written, so a
     * refused restore leaves the machine as it was.
     *
     * The delayed sends [saved] holds are armed against this machine's `clock`,
     * which is installed before a restore as before [initialize]; [wallNowMs]
     * is what time it is on the wall clock the saved `due`s were written
     * against. A send comes due when its saved moment does, and one already due
     * comes due now.
     *
     * @throws StateRefusal for a machine that has already started, a state
     *   saved from a document of another shape, a configuration that is not
     *   one of this document, or a value its variable's type cannot hold.
     */
    fun restore(saved: SavedState, wallNowMs: Long) {
        // The state as one of this machine: each record saved at an earlier
        // revision of its schema holds the defaults of the fields added since.
        val savedGrown = beginRestore(saved, savedShape)
        // Every part is judged before any is written, so a refused value leaves
        // the machine as it was; then each part reads its values again and
        // writes them. A part answers no closure over the values it read: a
        // closure's captures are the arguments of a JVM method, at most 255
        // slots with a `Long` or a `Double` taking two, and a part of
        // `kotlin_method_items` variables passed that, so the class failed to
        // load (`ClassFormatError: Too many arguments in method signature`).
        judgeVariablesPart0(savedGrown)
        restoreVariablesPart0(savedGrown)
        enterSaved(savedGrown, wallNowMs)
    }

    // Writes this part's variables from [savedGrown], which every judge part
    // has already held to its variables' types.
    private fun restoreVariablesPart0(savedGrown: SavedState) {
        vLengthy = SavedValues.string(savedGrown.variable("lengthy"), "lengthy", 8)
        vCompleted = SavedValues.uint32(savedGrown.variable("completed"), "completed")
        vErrors = SavedValues.uint32(savedGrown.variable("errors"), "errors")
    }

    /** [restore] at the host's wall clock now. */
    fun restore(saved: SavedState) = restore(saved, SavedState.wallClockMs())

    // docs/adr/0045: this machine as a child session of another's saved state —
    // saved with it, judged with it before anything is built, and restored in
    // place of initialized.
    override fun saveAsSession(wallNowMs: Long): SavedState = save(wallNowMs)

    override fun judgeAsSession(saved: SavedState) {
        val savedGrown = beginRestore(saved, savedShape)
        judgeVariablesPart0(savedGrown)
    }

    private fun judgeVariablesPart0(savedGrown: SavedState) {
        SavedValues.string(savedGrown.variable("lengthy"), "lengthy", 8)
        SavedValues.uint32(savedGrown.variable("completed"), "completed")
        SavedValues.uint32(savedGrown.variable("errors"), "errors")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // §scxml-6.4: a saved state names the `<invoke>`s whose child is running,
    // and a restore starts each again from its beginning. This document saves
    // only when every invoke is a static child session, a hybrid one among
    // declared candidates, or one a declared host invoker serves.
    override val staticInvokes: List<Pair<String, StaticInvokeStringState>> = listOf(
        "fits" to StaticInvokeStringState.Running,
        "over" to StaticInvokeStringState.Running,
        "wide" to StaticInvokeStringState.Running,
    )

    override fun restartInvoke(invokeId: String, state: StaticInvokeStringState) = deferStaticInvoke(invokeId, state)

    override val initialState: StaticInvokeStringState = StaticInvokeStringState.Running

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
    override val documentInitialTargets: List<EntryTarget<StaticInvokeStringState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticInvokeStringState, HistoryId>> =
            listOf(StateTarget(StaticInvokeStringState.Running))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: running's transition 0, as the microstep reads it.
        val transitionRunningAt0 = EnabledTransition<StaticInvokeStringState, HistoryId>(
            StaticInvokeStringState.Running,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: running's transition 1, as the microstep reads it.
        val transitionRunningAt1 = EnabledTransition<StaticInvokeStringState, HistoryId>(
            StaticInvokeStringState.Running,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: running's transition 2, as the microstep reads it.
        val transitionRunningAt2 = EnabledTransition<StaticInvokeStringState, HistoryId>(
            StaticInvokeStringState.Running,
            emptyList(),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: running's transition 3, as the microstep reads it.
        val transitionRunningAt3 = EnabledTransition<StaticInvokeStringState, HistoryId>(
            StaticInvokeStringState.Running,
            emptyList(),
            3,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticInvokeStringState? = when (stateId) {
        "running" -> StaticInvokeStringState.Running
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticInvokeStringState): String = when (state) {
        is StaticInvokeStringState.Running -> "running"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticInvokeStringState): Int = when (state) {
        is StaticInvokeStringState.Running -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticInvokeStringEvent? = when (name) {
        "done.invoke" -> StaticInvokeStringEvent.Done.Invoke.Self
        "done.invoke.fits" -> StaticInvokeStringEvent.Done.Invoke.Fits
        "done.invoke.over" -> StaticInvokeStringEvent.Done.Invoke.Over
        "done.invoke.wide" -> StaticInvokeStringEvent.Done.Invoke.Wide
        "error.execution" -> StaticInvokeStringEvent.Error.Execution
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticInvokeStringEvent): String? = when (event) {
        is StaticInvokeStringEvent.Done.Invoke.Self -> "done.invoke"
        is StaticInvokeStringEvent.Done.Invoke.Fits -> "done.invoke.fits"
        is StaticInvokeStringEvent.Done.Invoke.Over -> "done.invoke.over"
        is StaticInvokeStringEvent.Done.Invoke.Wide -> "done.invoke.wide"
        is StaticInvokeStringEvent.Error.Execution -> "error.execution"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticInvokeStringState, event: StaticInvokeStringEvent?): EnabledTransition<StaticInvokeStringState, HistoryId>? = when (state) {
        is StaticInvokeStringState.Running -> firstEnabledTransitionOfRunning(state, event)
    }


    // running's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfRunning(state: StaticInvokeStringState, event: StaticInvokeStringEvent?): EnabledTransition<StaticInvokeStringState, HistoryId>? = when {
        event is StaticInvokeStringEvent.Done.Invoke.Fits -> TransitionsPart0.transitionRunningAt0
        event is StaticInvokeStringEvent.Done.Invoke.Over -> TransitionsPart0.transitionRunningAt1
        event is StaticInvokeStringEvent.Done.Invoke.Wide -> TransitionsPart0.transitionRunningAt2
        event is StaticInvokeStringEvent.Error.Execution -> TransitionsPart0.transitionRunningAt3
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_invoke_string.scxml:23 :: _machine
    override fun onEntry(state: StaticInvokeStringState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticInvokeStringState.Running -> onEntryOfRunning()
        }
    }


    private fun onEntryOfRunning() {
                // SCE-MAP: static_invoke_string.scxml:30 :: running :: _state_body
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("fits", StaticInvokeStringState.Running)
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("over", StaticInvokeStringState.Running)
                // W3C SCXML 6.4: Defer invoked child state machine until macrostep end
                deferStaticInvoke("wide", StaticInvokeStringState.Running)
    }

    // W3C SCXML 6.4: defer the start of the child session of the
    // `<invoke type="scxml">` (a static child, or a hybrid one that names its
    // child by `srcexpr`) `invokeId`, held by `state`, to the macrostep's
    // end. One body for the two things that start a child: entering the state
    // (`onEntry` above) and a restore, which starts again each running
    // invocation a saved state lists (`restartInvoke`). The child is not saved,
    // so what a restore needs is exactly what entering the state does, and two
    // spellings of it would be two places a change to one is forgotten in the
    // other. A state that exits before the macrostep ends cancels the entry
    // (`cancelPendingInvokesForState`) in either case.
    //
    // Each invoke's start is a method of its own (`startInvokeOf<State>At<n>`,
    // `n` its place among its state's invokes), and this dispatches to it with
    // one call an arm, for the reason `onEntry` does.
    private fun deferStaticInvoke(invokeId: String, state: StaticInvokeStringState) {
        when (invokeId) {
            "fits" -> startInvokeOfRunningAt0(state)
            "over" -> startInvokeOfRunningAt1(state)
            "wide" -> startInvokeOfRunningAt2(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfRunningAt0(state: StaticInvokeStringState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "running.${nextInvokeStart("fits")}.fits"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(StaticInvokeStringSceSynthInvokeFitsStateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                    val childSeed = StaticInvokeStringSceSynthInvokeFitsStateMachine.InvokeParams()
                    try {
                        childSeed.title = com.sce.forge.runtime.SceChecked.bounded("wxyz", 4)
                    } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                        // W3C SCXML 5.7.1: report the failure and leave the value out.
                        raisePlatformError(StaticInvokeStringEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke> <param name='title'> expr failed to evaluate")
                    }
                    childSM.acceptParams(childSeed)

                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("fits", childSM, false, StaticInvokeStringEvent.Done.Invoke.Fits, "", generatedInvokeId, "", "static_invoke_string__sce_synth_invoke__fits", "fits")
                }
            }
    }

    private fun startInvokeOfRunningAt1(state: StaticInvokeStringState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "running.${nextInvokeStart("over")}.over"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(StaticInvokeStringSceSynthInvokeOverStateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                    val childSeed = StaticInvokeStringSceSynthInvokeOverStateMachine.InvokeParams()
                    try {
                        childSeed.title = com.sce.forge.runtime.SceChecked.bounded(vLengthy, 4)
                    } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                        // W3C SCXML 5.7.1: report the failure and leave the value out.
                        raisePlatformError(StaticInvokeStringEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke> <param name='title'> expr failed to evaluate")
                    }
                    childSM.acceptParams(childSeed)

                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("over", childSM, false, StaticInvokeStringEvent.Done.Invoke.Over, "", generatedInvokeId, "", "static_invoke_string__sce_synth_invoke__over", "over")
                }
            }
    }

    private fun startInvokeOfRunningAt2(state: StaticInvokeStringState) {
            run {
                // W3C SCXML 3.12.1: Generate invoke ID in "stateid.platformid.index" format;
                // the platform part is the number of this start (docs/adr/0045).
                val generatedInvokeId = "running.${nextInvokeStart("wide")}.wide"
                deferInvoke(state, generatedInvokeId) {

                    val childSM = adoptChild(StaticInvokeStringSceSynthInvokeWideStateMachine(), generatedInvokeId)
                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                    val childSeed = StaticInvokeStringSceSynthInvokeWideStateMachine.InvokeParams()
                    try {
                        childSeed.title = com.sce.forge.runtime.SceChecked.bounded("é€", 4)
                    } catch (_: com.sce.forge.runtime.AlgorithmFailure) {
                        // W3C SCXML 5.7.1: report the failure and leave the value out.
                        raisePlatformError(StaticInvokeStringEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<invoke> <param name='title'> expr failed to evaluate")
                    }
                    childSM.acceptParams(childSeed)

                    // W3C SCXML 6.4: Static ID for done.invoke/cancel, generated ID for child events
                    startInvoke("wide", childSM, false, StaticInvokeStringEvent.Done.Invoke.Wide, "", generatedInvokeId, "", "static_invoke_string__sce_synth_invoke__wide", "wide")
                }
            }
    }

    // docs/adr/0045, section 3, steps 1 and 3: the machine of a running child a
    // saved state lists, built as the `<invoke>` that started it builds it and
    // with what a start does with the child once built. Nothing is evaluated here:
    // no `<param>`, no `srcexpr`, no `idlocation` — the child resumes where it
    // stood, and a hybrid child is the candidate its saved `document` names,
    // whatever the `srcexpr` reads now.
    //
    // Each invoke's child is built by a method of its own
    // (`savedChildOf<State>At<n>`), and this dispatches to it with one
    // call an arm, for the reason `onEntry` does.
    override fun buildSavedChild(child: SavedChild): ResumedChild<StaticInvokeStringEvent> = when (child.id) {
        "fits" -> savedChildOfRunningAt0(child)
        "over" -> savedChildOfRunningAt1(child)
        "wide" -> savedChildOfRunningAt2(child)
        else -> throw StateRefusal("the document has no child session '${child.id}'")
    }


    private fun savedChildOfRunningAt0(child: SavedChild): ResumedChild<StaticInvokeStringEvent> =
        if (child.document == "static_invoke_string__sce_synth_invoke__fits") {
            ResumedChild(
                StaticInvokeStringSceSynthInvokeFitsStateMachine(),
                false, StaticInvokeStringEvent.Done.Invoke.Fits, "", "", "fits",
            )
        } else {
            throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    private fun savedChildOfRunningAt1(child: SavedChild): ResumedChild<StaticInvokeStringEvent> =
        if (child.document == "static_invoke_string__sce_synth_invoke__over") {
            ResumedChild(
                StaticInvokeStringSceSynthInvokeOverStateMachine(),
                false, StaticInvokeStringEvent.Done.Invoke.Over, "", "", "over",
            )
        } else {
            throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    private fun savedChildOfRunningAt2(child: SavedChild): ResumedChild<StaticInvokeStringEvent> =
        if (child.document == "static_invoke_string__sce_synth_invoke__wide") {
            ResumedChild(
                StaticInvokeStringSceSynthInvokeWideStateMachine(),
                false, StaticInvokeStringEvent.Done.Invoke.Wide, "", "", "wide",
            )
        } else {
            throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_invoke_string.scxml:23 :: _machine
    override fun onExit(state: StaticInvokeStringState) {
        when (state) {
            is StaticInvokeStringState.Running -> onExitOfRunning()
        }
    }


    private fun onExitOfRunning() {
                // SCE-MAP: static_invoke_string.scxml:30 :: running :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StaticInvokeStringState.Running)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("fits")
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("over")
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("wide")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_invoke_string.scxml:23 :: _machine
    override fun executeTransitionContent(source: StaticInvokeStringState, transitionIndex: Int) {
        when (source) {
            is StaticInvokeStringState.Running -> transitionContentOfRunning(transitionIndex)
        }
    }


    // The content of `running`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfRunning(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfRunningAt0()
            1 -> transitionContentOfRunningAt1()
            2 -> transitionContentOfRunningAt2()
            3 -> transitionContentOfRunningAt3()
            else -> {}
        }
    }


    private fun transitionContentOfRunningAt0() {
                // SCE-MAP: static_invoke_string.scxml:76 :: running :: _transition_0

            if (try { vCompleted = com.sce.forge.runtime.SceChecked.add(vCompleted, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeStringEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='completed'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfRunningAt1() {
                // SCE-MAP: static_invoke_string.scxml:79 :: running :: _transition_1

            if (try { vCompleted = com.sce.forge.runtime.SceChecked.add(vCompleted, 10.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeStringEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='completed'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfRunningAt2() {
                // SCE-MAP: static_invoke_string.scxml:82 :: running :: _transition_2

            if (try { vCompleted = com.sce.forge.runtime.SceChecked.add(vCompleted, 100.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeStringEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='completed'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfRunningAt3() {
                // SCE-MAP: static_invoke_string.scxml:85 :: running :: _transition_3

            if (try { vErrors = com.sce.forge.runtime.SceChecked.add(vErrors, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(StaticInvokeStringEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='errors'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
