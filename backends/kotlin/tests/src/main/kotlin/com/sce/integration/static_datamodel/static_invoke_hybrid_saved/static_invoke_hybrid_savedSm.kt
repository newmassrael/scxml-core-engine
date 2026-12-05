// SCE-GENERATED — DO NOT EDIT
// source-hash: 7865cbba1437ac62a7413296a819ae1327237e7cf001f33e7509925ac699e3b6
// source: static_invoke_hybrid_saved.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_invoke_hybrid_saved.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_invoke_hybrid_saved.scxml:27 :: _machine

package com.sce.integration.static_datamodel.static_invoke_hybrid_saved

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticInvokeHybridSavedState : State {
    data object After : StaticInvokeHybridSavedState
    data object Working : StaticInvokeHybridSavedState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticInvokeHybridSavedEvent : Event {
    data object Bump : StaticInvokeHybridSavedEvent
    sealed interface Done : StaticInvokeHybridSavedEvent {
        sealed interface Invoke : Done {
            data object Watch : Invoke
        }
    }
    data object Swap : StaticInvokeHybridSavedEvent
}
// --- State Machine (W3C SCXML) ---

class StaticInvokeHybridSavedStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticInvokeHybridSavedState, StaticInvokeHybridSavedEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `pick` datamodel variable, the machine's own. */
    private var vPick: String = "static_hybrid_watcher.scxml"
    /** W3C SCXML 5.2: the `base` datamodel variable, the machine's own. */
    private var vBase: UInt = 4.toUInt()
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
        var base: UInt? = null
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
        vPick = params.pick ?: ("static_hybrid_watcher.scxml")
        vBase = params.base ?: (4.toUInt())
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
        val configuration: Set<StaticInvokeHybridSavedState>,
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
        first = "f86ee6b2a368019b8e1fdad9e63e1a2c94c4fe8037e7a0815c468753bfd23715",
        revised = "f58e4e0ef0bd5c4afde2c75a7f3bd909a92ae6b85dc2f2e96a794adb38e370d9",
        format2First = "f86ee6b2a368019b8e1fdad9e63e1a2c94c4fe8037e7a0815c468753bfd23715",
        format2Revised = "f58e4e0ef0bd5c4afde2c75a7f3bd909a92ae6b85dc2f2e96a794adb38e370d9",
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
        variables += "base" to SavedValues.of(vBase)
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
        vBase = SavedValues.uint32(savedGrown.variable("base"), "base")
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
        SavedValues.uint32(savedGrown.variable("base"), "base")
        SavedValues.uint32(savedGrown.variable("completed"), "completed")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // §scxml-6.4: a saved state names the `<invoke>`s whose child is running,
    // and a restore starts each again from its beginning. This document saves
    // only when every invoke is a static child session, a hybrid one among
    // declared candidates, or one a declared host invoker serves.
    override val staticInvokes: List<Pair<String, StaticInvokeHybridSavedState>> = listOf(
        "watch" to StaticInvokeHybridSavedState.Working,
    )

    override fun restartInvoke(invokeId: String, state: StaticInvokeHybridSavedState) = deferStaticInvoke(invokeId, state)

    override val initialState: StaticInvokeHybridSavedState = StaticInvokeHybridSavedState.Working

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
    override val documentInitialTargets: List<EntryTarget<StaticInvokeHybridSavedState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticInvokeHybridSavedState, HistoryId>> =
            listOf(StateTarget(StaticInvokeHybridSavedState.Working))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: working's transition 0, as the microstep reads it.
        val transitionWorkingAt0 = EnabledTransition<StaticInvokeHybridSavedState, HistoryId>(
            StaticInvokeHybridSavedState.Working,
            emptyList(),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: working's transition 1, as the microstep reads it.
        val transitionWorkingAt1 = EnabledTransition<StaticInvokeHybridSavedState, HistoryId>(
            StaticInvokeHybridSavedState.Working,
            emptyList(),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: working's transition 2, as the microstep reads it.
        val transitionWorkingAt2 = EnabledTransition<StaticInvokeHybridSavedState, HistoryId>(
            StaticInvokeHybridSavedState.Working,
            listOf(StateTarget(StaticInvokeHybridSavedState.After)),
            2,
            hasActions = true,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticInvokeHybridSavedState? = when (stateId) {
        "after" -> StaticInvokeHybridSavedState.After
        "working" -> StaticInvokeHybridSavedState.Working
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticInvokeHybridSavedState): String = when (state) {
        is StaticInvokeHybridSavedState.After -> "after"
        is StaticInvokeHybridSavedState.Working -> "working"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticInvokeHybridSavedState): Int = when (state) {
        is StaticInvokeHybridSavedState.After -> 1
        is StaticInvokeHybridSavedState.Working -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticInvokeHybridSavedEvent? = when (name) {
        "bump" -> StaticInvokeHybridSavedEvent.Bump
        "done.invoke.watch" -> StaticInvokeHybridSavedEvent.Done.Invoke.Watch
        "swap" -> StaticInvokeHybridSavedEvent.Swap
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticInvokeHybridSavedEvent): String? = when (event) {
        is StaticInvokeHybridSavedEvent.Bump -> "bump"
        is StaticInvokeHybridSavedEvent.Done.Invoke.Watch -> "done.invoke.watch"
        is StaticInvokeHybridSavedEvent.Swap -> "swap"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticInvokeHybridSavedState, event: StaticInvokeHybridSavedEvent?): EnabledTransition<StaticInvokeHybridSavedState, HistoryId>? = when (state) {
        is StaticInvokeHybridSavedState.Working -> firstEnabledTransitionOfWorking(state, event)
        else -> null
    }


    // working's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfWorking(state: StaticInvokeHybridSavedState, event: StaticInvokeHybridSavedEvent?): EnabledTransition<StaticInvokeHybridSavedState, HistoryId>? = when {
        event is StaticInvokeHybridSavedEvent.Bump -> TransitionsPart0.transitionWorkingAt0
        event is StaticInvokeHybridSavedEvent.Swap -> TransitionsPart0.transitionWorkingAt1
        event is StaticInvokeHybridSavedEvent.Done.Invoke.Watch -> TransitionsPart0.transitionWorkingAt2
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_invoke_hybrid_saved.scxml:27 :: _machine
    override fun onEntry(state: StaticInvokeHybridSavedState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticInvokeHybridSavedState.After -> onEntryOfAfter()
            is StaticInvokeHybridSavedState.Working -> onEntryOfWorking()
        }
    }


    private fun onEntryOfAfter() {
                // SCE-MAP: static_invoke_hybrid_saved.scxml:54 :: after :: _state_body
    }

    private fun onEntryOfWorking() {
                // SCE-MAP: static_invoke_hybrid_saved.scxml:34 :: working :: _state_body
                // W3C SCXML 3.8: Onentry block 1/1
                run {

            if (try { vBase = com.sce.forge.runtime.SceChecked.add(vBase, 3.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return@run
            }
                }
                // W3C SCXML 6.4: Defer the hybrid invoke until macrostep end. `deferStaticInvoke`
                // starts it — for entering the state and for a restore alike, so the two
                // cannot start it differently.
                deferStaticInvoke("watch", StaticInvokeHybridSavedState.Working)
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
    private fun deferStaticInvoke(invokeId: String, state: StaticInvokeHybridSavedState) {
        when (invokeId) {
            "watch" -> startInvokeOfWorkingAt0(state)
            else -> error("the document has no child session '$invokeId' (codegen invariant)")
        }
    }


    private fun startInvokeOfWorkingAt0(state: StaticInvokeHybridSavedState) {
                // W3C SCXML 6.4: Hybrid invoke — runtime expression evaluation + dynamic child
                // C++ parity: StateMachine::createFromSCXMLString() / FileLoadingHelper::loadScxmlFile()
                run {
                    // docs/adr/0045: the platform part of the id is the number of
                    // this start, so the id comes from the tree alone.
                    val generatedInvokeId = "working.${nextInvokeStart("watch")}.watch"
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
                                "static_hybrid_watcher" -> adoptChild(StaticHybridWatcherStateMachine(), generatedInvokeId).also { child ->
                                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                                    val childSeed = StaticHybridWatcherStateMachine.InvokeParams()
                                    childSeed.start = vBase
                                    child.acceptParams(childSeed)

                                }
                                "static_hybrid_holder" -> adoptChild(StaticHybridHolderStateMachine(), generatedInvokeId).also { child ->
                                    // W3C SCXML 6.4.1: hand the child the values this invoke names
                                    val childSeed = StaticHybridHolderStateMachine.InvokeParams()
                                    childSeed.start = vBase
                                    child.acceptParams(childSeed)

                                }
                                else -> {
                                    // The failure the Interpreter reports when a
                                    // document will not load: nothing to create.
                                    return@deferInvoke
                                }
                            }

                            startInvoke("watch", childSM, false, StaticInvokeHybridSavedEvent.Done.Invoke.Watch, "", generatedInvokeId, __sceSelected, __sceSelected, "watch")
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
    override fun buildSavedChild(child: SavedChild): ResumedChild<StaticInvokeHybridSavedEvent> = when (child.id) {
        "watch" -> savedChildOfWorkingAt0(child)
        else -> throw StateRefusal("the document has no child session '${child.id}'")
    }


    private fun savedChildOfWorkingAt0(child: SavedChild): ResumedChild<StaticInvokeHybridSavedEvent> =
        when (child.document) {
            "static_hybrid_watcher" -> ResumedChild(
                StaticHybridWatcherStateMachine(),
                false, StaticInvokeHybridSavedEvent.Done.Invoke.Watch, "", "static_hybrid_watcher", "watch",
            )
            "static_hybrid_holder" -> ResumedChild(
                StaticHybridHolderStateMachine(),
                false, StaticInvokeHybridSavedEvent.Done.Invoke.Watch, "", "static_hybrid_holder", "watch",
            )
            else -> throw StateRefusal("invokes names '${child.id}' running '${child.document}', a document that `<invoke>` does not start")
        }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_invoke_hybrid_saved.scxml:27 :: _machine
    override fun onExit(state: StaticInvokeHybridSavedState) {
        when (state) {
            is StaticInvokeHybridSavedState.After -> onExitOfAfter()
            is StaticInvokeHybridSavedState.Working -> onExitOfWorking()
        }
    }


    private fun onExitOfAfter() {
                // SCE-MAP: static_invoke_hybrid_saved.scxml:54 :: after :: _state_body
    }

    private fun onExitOfWorking() {
                // SCE-MAP: static_invoke_hybrid_saved.scxml:34 :: working :: _state_body
                // W3C SCXML 6.4: Cancel pending invokes for exited state (deferred but not yet executed)
                cancelPendingInvokesForState(StaticInvokeHybridSavedState.Working)
                // W3C SCXML 6.4: Cancel active invoked child on state exit
                cancelInvoke("watch")
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_invoke_hybrid_saved.scxml:27 :: _machine
    override fun executeTransitionContent(source: StaticInvokeHybridSavedState, transitionIndex: Int) {
        when (source) {
            is StaticInvokeHybridSavedState.Working -> transitionContentOfWorking(transitionIndex)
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
            2 -> transitionContentOfWorkingAt2()
            else -> {}
        }
    }


    private fun transitionContentOfWorkingAt0() {
                // SCE-MAP: static_invoke_hybrid_saved.scxml:42 :: working :: _transition_0

            if (try { vBase = com.sce.forge.runtime.SceChecked.add(vBase, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfWorkingAt1() {
                // SCE-MAP: static_invoke_hybrid_saved.scxml:45 :: working :: _transition_1

            vPick = "static_hybrid_holder.scxml"
    }

    private fun transitionContentOfWorkingAt2() {
                // SCE-MAP: static_invoke_hybrid_saved.scxml:48 :: working :: _transition_2

            if (try { vCompleted = com.sce.forge.runtime.SceChecked.add(vCompleted, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }
}
