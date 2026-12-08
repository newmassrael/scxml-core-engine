// SCE-GENERATED — DO NOT EDIT
// source-hash: 9c23ee2ec8f97a04391a228b07881766612054c2473fc4d390345211ebb06d98
// source: static_child_host_hybrid.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_child_host_hybrid.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_child_host_hybrid.scxml:19 :: _machine

package com.sce.integration.static_datamodel.static_child_host_hybrid

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticChildHostHybridState : State {
    data object Idle : StaticChildHostHybridState
    data object Working : StaticChildHostHybridState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticChildHostHybridEvent : Event {
    data object Again : StaticChildHostHybridEvent
    data object Back : StaticChildHostHybridEvent
    sealed interface Done : StaticChildHostHybridEvent {
        sealed interface Invoke : Done {
            data object Work : Invoke
        }
    }
}
// --- State Machine (W3C SCXML) ---

// ── W3C SCXML G.7: `<sce:action>` host dispatch ───────────────────────
/**
 * W3C SCXML G.7: host operations dispatched by `<sce:action>`.
 * The host supplies the side effects while the statechart keeps each
 * operation symbolic. No runtime script engine is involved.
 */
interface StaticChildHostHybridActions {
    fun actionsForWork0jStaticHostedFirst(): StaticHostedFirstActions
    fun actionsForWork0jStaticHostedSecond(): StaticHostedSecondActions
}

/**
 * [StaticChildHostHybridActions] that performs nothing and records every call in order —
 * the host a test drives the machine with. Read [calls] after the machine
 * has run; each call is compared by value.
 */
class RecordingStaticChildHostHybridActions(
    /** Answers the host [StaticHostedFirstActions] is asked for; the test keeps what it answers. */
    private val actionsForWork0jStaticHostedFirstSource: () -> StaticHostedFirstActions,
    /** Answers the host [StaticHostedSecondActions] is asked for; the test keeps what it answers. */
    private val actionsForWork0jStaticHostedSecondSource: () -> StaticHostedSecondActions,
) : StaticChildHostHybridActions {
    /** One recorded host call. */
    sealed interface Call {
        data object ActionsForWork0jStaticHostedFirst : Call
        data object ActionsForWork0jStaticHostedSecond : Call
    }

    private val sceRecorded = mutableListOf<Call>()

    /** Every call so far, oldest first. */
    val calls: List<Call>
        get() = sceRecorded.toList()

    /** Forget the calls recorded so far. */
    fun clear() {
        sceRecorded.clear()
    }

    override fun actionsForWork0jStaticHostedFirst(): StaticHostedFirstActions {
        sceRecorded += Call.ActionsForWork0jStaticHostedFirst
        return actionsForWork0jStaticHostedFirstSource()
    }
    override fun actionsForWork0jStaticHostedSecond(): StaticHostedSecondActions {
        sceRecorded += Call.ActionsForWork0jStaticHostedSecond
        return actionsForWork0jStaticHostedSecondSource()
    }
}

class StaticChildHostHybridStateMachine(
    /**
     * W3C SCXML G.7: the host implementation every `<sce:action>` in this
     * document calls directly (`actions.<op>(…)`) instead of the script
     * engine.
     *
     * A constructor parameter rather than a setter, because the initial
     * state's `<onentry>` can already perform an act — a host installed
     * afterwards would arrive one act too late. It leads the parameter list
     * so it stays in the same position whether or not this machine also
     * takes a script engine.
     */
    private val actions: StaticChildHostHybridActions,
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticChildHostHybridState, StaticChildHostHybridEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `pick` datamodel variable, the machine's own. */
    private var vPick: String = "static_hosted_first.scxml"
    /** W3C SCXML 5.2: the `completed` datamodel variable, published (`sce:direction="out"`). */
    private var vCompleted: UInt = 0.toUInt()

    /** What the published `completed` holds. */
    val completed: UInt get() = vCompleted

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var pick: String? = null
        var completed: UInt? = null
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
        vPick = params.pick ?: ("static_hosted_first.scxml")
        vCompleted = params.completed ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val completed: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticChildHostHybridState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        completed = vCompleted,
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
        first = "2a6b932ecb9cccbb0f8ab9a2240ee9869d2a0cfc9784a29c0c34179f7233c3a7",
        revised = "a9ff088d356eecf3d7894cb19058246e32c6f105acea5a0cee1c3f6edee1665a",
        format2First = "2a6b932ecb9cccbb0f8ab9a2240ee9869d2a0cfc9784a29c0c34179f7233c3a7",
        format2Revised = "a9ff088d356eecf3d7894cb19058246e32c6f105acea5a0cee1c3f6edee1665a",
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
        variables += "pick" to SavedValues.of(vPick)
        variables += "completed" to SavedValues.of(vCompleted)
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
        vPick = SavedValues.string(savedGrown.variable("pick"), "pick", 48)
        vCompleted = SavedValues.uint32(savedGrown.variable("completed"), "completed")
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
        SavedValues.string(savedGrown.variable("pick"), "pick", 48)
        SavedValues.uint32(savedGrown.variable("completed"), "completed")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // §scxml-6.4: a saved state names the `<invoke>`s whose child is running,
    // and a restore starts each again from its beginning. This document saves
    // only when every invoke is a static child session, a hybrid one among
    // declared candidates, or one a declared host invoker serves.
    override val staticInvokes: List<Pair<String, StaticChildHostHybridState>> = listOf(
        "work" to StaticChildHostHybridState.Working,
    )

    override fun restartInvoke(invokeId: String, state: StaticChildHostHybridState) = deferStaticInvoke(invokeId, state)

    override val initialState: StaticChildHostHybridState = StaticChildHostHybridState.Working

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
    override val documentInitialTargets: List<EntryTarget<StaticChildHostHybridState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticChildHostHybridState, HistoryId>> =
            listOf(StateTarget(StaticChildHostHybridState.Working))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<StaticChildHostHybridState, HistoryId>(
            StaticChildHostHybridState.Idle,
            listOf(StateTarget(StaticChildHostHybridState.Working)),
            0,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: working's transition 0, as the microstep reads it.
        val transitionWorkingAt0 = EnabledTransition<StaticChildHostHybridState, HistoryId>(
            StaticChildHostHybridState.Working,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: working's transition 1, as the microstep reads it.
        val transitionWorkingAt1 = EnabledTransition<StaticChildHostHybridState, HistoryId>(
            StaticChildHostHybridState.Working,
            listOf(StateTarget(StaticChildHostHybridState.Idle)),
            1,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticChildHostHybridState? = when (stateId) {
        "idle" -> StaticChildHostHybridState.Idle
        "working" -> StaticChildHostHybridState.Working
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticChildHostHybridState): String = when (state) {
        is StaticChildHostHybridState.Idle -> "idle"
        is StaticChildHostHybridState.Working -> "working"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticChildHostHybridState): Int = when (state) {
        is StaticChildHostHybridState.Idle -> 1
        is StaticChildHostHybridState.Working -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticChildHostHybridEvent? = when (name) {
        "again" -> StaticChildHostHybridEvent.Again
        "back" -> StaticChildHostHybridEvent.Back
        "done.invoke.work" -> StaticChildHostHybridEvent.Done.Invoke.Work
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticChildHostHybridEvent): String? = when (event) {
        is StaticChildHostHybridEvent.Again -> "again"
        is StaticChildHostHybridEvent.Back -> "back"
        is StaticChildHostHybridEvent.Done.Invoke.Work -> "done.invoke.work"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticChildHostHybridState, event: StaticChildHostHybridEvent?): EnabledTransition<StaticChildHostHybridState, HistoryId>? = when (state) {
        is StaticChildHostHybridState.Idle -> firstEnabledTransitionOfIdle(state, event)
        is StaticChildHostHybridState.Working -> firstEnabledTransitionOfWorking(state, event)
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: StaticChildHostHybridState, event: StaticChildHostHybridEvent?): EnabledTransition<StaticChildHostHybridState, HistoryId>? = when {
        event is StaticChildHostHybridEvent.Back -> TransitionsPart0.transitionIdleAt0
        else -> null
    }


    // working's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWorking(state: StaticChildHostHybridState, event: StaticChildHostHybridEvent?): EnabledTransition<StaticChildHostHybridState, HistoryId>? = when {
        event is StaticChildHostHybridEvent.Done.Invoke.Work -> TransitionsPart0.transitionWorkingAt0
        event is StaticChildHostHybridEvent.Again -> TransitionsPart0.transitionWorkingAt1
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_child_host_hybrid.scxml:19 :: _machine
    override fun onEntry(state: StaticChildHostHybridState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticChildHostHybridState.Idle -> onEntryOfIdle()
            is StaticChildHostHybridState.Working -> onEntryOfWorking()
        }
    }


    private fun onEntryOfIdle() {
                // SCE-MAP: static_child_host_hybrid.scxml:35 :: idle :: _state_body
    }

    private fun onEntryOfWorking() {
                // SCE-MAP: static_child_host_hybrid.scxml:25 :: working :: _state_body
                // W3C SCXML 6.4: Defer the hybrid invoke until macrostep end. `deferStaticInvoke`
                // starts it — for entering the state and for a restore alike, so the two
                // cannot start it differently.
                deferStaticInvoke("work", StaticChildHostHybridState.Working)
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
    private fun deferStaticInvoke(invokeId: String, state: StaticChildHostHybridState) {
        when (invokeId) {
            "work" -> startInvokeOfWorkingAt0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfWorkingAt0(state: StaticChildHostHybridState) {
                // W3C SCXML 6.4: Hybrid invoke — runtime expression evaluation + dynamic child
                // C++ parity: StateMachine::createFromSCXMLString() / FileLoadingHelper::loadScxmlFile()
                run {
                    // docs/adr/0045: the platform part of the id is the number of
                    // this start, so the id comes from the tree alone.
                    val generatedInvokeId = "working.${nextInvokeStart("work")}.work"
                    deferInvoke(state, generatedInvokeId) {
                        try {
                            // §scxml-6.4: the `srcexpr` names the document to start.
                            val filePath: String = vPick
                            // §scxml-6.4 + SCE_ACCEPTED_SUBSET.md §2.13: the value
                            // chooses among the declared candidates, matched on the
                            // document stem so `file:x.scxml` and `./x.scxml` name
                            // one child. `startInvoke` takes a star-projected
                            // machine, so only the construction differs here.
                            // docs/adr/0045: each candidate takes its id where it
                            // is built, before it is handed an argument.
                            val __sceSelected = DocumentStem.of(filePath)
                            val childSM = when (__sceSelected) {
                                "static_hosted_first" -> adoptChild(StaticHostedFirstStateMachine(actions.actionsForWork0jStaticHostedFirst()), generatedInvokeId)
                                "static_hosted_second" -> adoptChild(StaticHostedSecondStateMachine(actions.actionsForWork0jStaticHostedSecond()), generatedInvokeId)
                                else -> {
                                    // The failure the Interpreter reports when a
                                    // document will not load: nothing to create.
                                    return@deferInvoke
                                }
                            }

                            startInvoke("work", childSM, false, StaticChildHostHybridEvent.Done.Invoke.Work, "", generatedInvokeId, __sceSelected, __sceSelected, "work")
                        } catch (_: Exception) {
                            // W3C SCXML 6.4: the child could not be started. Evaluation
                            // failure no longer reaches here — it has its own raise above,
                            // under the one wording every emitter uses for that fact.
                        }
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
    override fun buildSavedChild(child: SavedChild): ResumedChild<StaticChildHostHybridEvent> = when (child.id) {
        "work" -> savedChildOfWorkingAt0(child)
        else -> throw StateRefusal("the document has no child session '${child.id}'")
    }


    private fun savedChildOfWorkingAt0(child: SavedChild): ResumedChild<StaticChildHostHybridEvent> =
        when (child.document) {
            "static_hosted_first" -> ResumedChild(
                StaticHostedFirstStateMachine(actions.actionsForWork0jStaticHostedFirst()),
                false, StaticChildHostHybridEvent.Done.Invoke.Work, "", "static_hosted_first", "work",
            )
            "static_hosted_second" -> ResumedChild(
                StaticHostedSecondStateMachine(actions.actionsForWork0jStaticHostedSecond()),
                false, StaticChildHostHybridEvent.Done.Invoke.Work, "", "static_hosted_second", "work",
            )
            else -> throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_child_host_hybrid.scxml:19 :: _machine
    override fun onExit(state: StaticChildHostHybridState) {
        when (state) {
            is StaticChildHostHybridState.Idle -> onExitOfIdle()
            is StaticChildHostHybridState.Working -> onExitOfWorking()
        }
    }


    private fun onExitOfIdle() {
                // SCE-MAP: static_child_host_hybrid.scxml:35 :: idle :: _state_body
    }

    private fun onExitOfWorking() {
                // SCE-MAP: static_child_host_hybrid.scxml:25 :: working :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StaticChildHostHybridState.Working)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("work")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_child_host_hybrid.scxml:19 :: _machine
    override fun executeTransitionContent(source: StaticChildHostHybridState, transitionIndex: Int) {
        when (source) {
            is StaticChildHostHybridState.Working -> transitionContentOfWorking(transitionIndex)
            else -> {}
        }
    }


    // The content of `working`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfWorking(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfWorkingAt0()
            1 -> transitionContentOfWorkingAt1()
            else -> {}
        }
    }


    private fun transitionContentOfWorkingAt0() {
                // SCE-MAP: static_child_host_hybrid.scxml:28 :: working :: _transition_0

            if (try { vCompleted = com.sce.forge.runtime.SceChecked.add(vCompleted, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfWorkingAt1() {
                // SCE-MAP: static_child_host_hybrid.scxml:31 :: working :: _transition_1

            vPick = "static_hosted_second.scxml"
    }
}
