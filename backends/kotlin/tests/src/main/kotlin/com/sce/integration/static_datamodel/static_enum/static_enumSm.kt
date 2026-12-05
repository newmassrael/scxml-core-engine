// SCE-GENERATED — DO NOT EDIT
// source-hash: 31bfe8766f7102992eb88a480009c853ee17875d0d12da1ba220bf9a022bf070
// source: static_enum.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/static_enum.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: static_enum.scxml:12 :: _machine

package com.sce.integration.static_datamodel.static_enum

import com.sce.runtime.*


// --- States (W3C SCXML 3.2) ---

sealed interface StaticEnumState : State {
    data object Browsing : StaticEnumState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface StaticEnumEvent : Event {
    data object Agenda : StaticEnumEvent
    data object Back : StaticEnumEvent
    data object Swap : StaticEnumEvent
    data object Zoom : StaticEnumEvent
}
// ── SCE Accepted Subset §2.15: sce-static enum and record variable classes ─────
/** SCE Accepted Subset §2.15: an `enum:ViewMode` datamodel value. */
enum class StaticEnumViewModeEnum(val declaredName: String) {
    MONTH("month"),
    WEEK("week"),
    DAY("day"),
    AGENDA_LIST("agenda_list");

    /** This value as a saved state writes it. */
    fun toSaved(): Any = declaredName

    /** The number the enum document declares for this value. */
    fun toUnderlying(): UByte = when (this) {
        MONTH -> 0u.toUByte()
        WEEK -> 1u.toUByte()
        DAY -> 2u.toUByte()
        AGENDA_LIST -> 3u.toUByte()
    }

    companion object {
        /** The value a saved state holds, refused unless it is one. */
        fun fromSaved(value: Any?, what: String): StaticEnumViewModeEnum {
            val declared = SavedValues.string(value, what)
            return entries.firstOrNull { it.declaredName == declared }
                ?: throw StateRefusal("'$what' ($declared) is not a variant of ViewMode")
        }

        /** The variant that declares [raw], or null for a number no variant declares. */
        fun fromUnderlying(raw: UByte): StaticEnumViewModeEnum? = entries.firstOrNull { it.toUnderlying() == raw }
    }
}
// --- State Machine (W3C SCXML) ---

class StaticEnumStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<StaticEnumState, StaticEnumEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `layout` datamodel variable, published (`sce:direction="out"`). */
    private var vLayout: StaticEnumViewModeEnum = StaticEnumViewModeEnum.MONTH

    /** What the published `layout` holds. */
    val layout: StaticEnumViewModeEnum get() = vLayout
    /** W3C SCXML 5.2: the `previous` datamodel variable, the machine's own. */
    private var vPrevious: StaticEnumViewModeEnum = StaticEnumViewModeEnum.MONTH
    /** W3C SCXML 5.2: the `changes` datamodel variable, published (`sce:direction="out"`). */
    private var vChanges: UInt = 0.toUInt()

    /** What the published `changes` holds. */
    val changes: UInt get() = vChanges

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var changes: UInt? = null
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
        vLayout = StaticEnumViewModeEnum.MONTH
        vPrevious = StaticEnumViewModeEnum.MONTH
        vChanges = params.changes ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val layout: StaticEnumViewModeEnum,
        val changes: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<StaticEnumState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        layout = vLayout,
        changes = vChanges,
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
        first = "520180e6f3f0c0a8ba6940f472c5d101a70edffe748e29d09589295b8c6ea8eb",
        revised = "287bca93940141dc0a8bb0516a22420ab9fd19d66a3332aee27231f47c2b6fda",
        format2First = "f4b82d70d61f1a107887fbbef7b3f95ff21face9f668501207e0d75867026323",
        format2Revised = "ecefc2229c4f081c4c6dc1ac139be1e3cab924452a146a1fd066aa138f25c98e",
        records = listOf(
        ),
        enums = listOf(
            EnumLineage(
                key = "enum:enum_view_mode.scxml",
                revision = 1,
                revisions = listOf(),
                added = listOf(
                ),
                holders = listOf(
                    EnumHolder("layout", null, false),
                    EnumHolder("previous", null, false),
                ),
            ),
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
        variables += "layout" to vLayout.toSaved()
        variables += "previous" to vPrevious.toSaved()
        variables += "changes" to SavedValues.of(vChanges)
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
        vLayout = StaticEnumViewModeEnum.fromSaved(savedGrown.variable("layout"), "layout")
        vPrevious = StaticEnumViewModeEnum.fromSaved(savedGrown.variable("previous"), "previous")
        vChanges = SavedValues.uint32(savedGrown.variable("changes"), "changes")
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
        StaticEnumViewModeEnum.fromSaved(savedGrown.variable("layout"), "layout")
        StaticEnumViewModeEnum.fromSaved(savedGrown.variable("previous"), "previous")
        SavedValues.uint32(savedGrown.variable("changes"), "changes")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    override val initialState: StaticEnumState = StaticEnumState.Browsing

    // W3C SCXML 6.2: which entry point a host must drive this machine with in
    // the synchronous mode. The same verdict the generate manifest publishes
    // as `needs_event_scheduler`.
    override val needsEventScheduler: Boolean = false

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
    override val documentInitialTargets: List<EntryTarget<StaticEnumState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val documentInitialTargetList: List<EntryTarget<StaticEnumState, HistoryId>> =
            listOf(StateTarget(StaticEnumState.Browsing))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: browsing's transition 0, as the microstep reads it.
        val transitionBrowsingAt0 = EnabledTransition<StaticEnumState, HistoryId>(
            StaticEnumState.Browsing,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: browsing's transition 1, as the microstep reads it.
        val transitionBrowsingAt1 = EnabledTransition<StaticEnumState, HistoryId>(
            StaticEnumState.Browsing,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: browsing's transition 2, as the microstep reads it.
        val transitionBrowsingAt2 = EnabledTransition<StaticEnumState, HistoryId>(
            StaticEnumState.Browsing,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: browsing's transition 3, as the microstep reads it.
        val transitionBrowsingAt3 = EnabledTransition<StaticEnumState, HistoryId>(
            StaticEnumState.Browsing,
            emptyList(),
            3,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: browsing's transition 4, as the microstep reads it.
        val transitionBrowsingAt4 = EnabledTransition<StaticEnumState, HistoryId>(
            StaticEnumState.Browsing,
            emptyList(),
            4,
            hasActions = true,
            isInternal = true,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): StaticEnumState? = when (stateId) {
        "browsing" -> StaticEnumState.Browsing
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: StaticEnumState): String = when (state) {
        is StaticEnumState.Browsing -> "browsing"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: StaticEnumState): Int = when (state) {
        is StaticEnumState.Browsing -> 0
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): StaticEnumEvent? = when (name) {
        "agenda" -> StaticEnumEvent.Agenda
        "back" -> StaticEnumEvent.Back
        "swap" -> StaticEnumEvent.Swap
        "zoom" -> StaticEnumEvent.Zoom
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: StaticEnumEvent): String? = when (event) {
        is StaticEnumEvent.Agenda -> "agenda"
        is StaticEnumEvent.Back -> "back"
        is StaticEnumEvent.Swap -> "swap"
        is StaticEnumEvent.Zoom -> "zoom"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: StaticEnumState, event: StaticEnumEvent?): EnabledTransition<StaticEnumState, HistoryId>? = when (state) {
        is StaticEnumState.Browsing -> firstEnabledTransitionOfBrowsing(state, event)
    }


    // browsing's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfBrowsing(state: StaticEnumState, event: StaticEnumEvent?): EnabledTransition<StaticEnumState, HistoryId>? = when {
        event is StaticEnumEvent.Zoom && vLayout == StaticEnumViewModeEnum.MONTH -> TransitionsPart0.transitionBrowsingAt0
        event is StaticEnumEvent.Zoom && vLayout == StaticEnumViewModeEnum.WEEK -> TransitionsPart0.transitionBrowsingAt1
        event is StaticEnumEvent.Back && vLayout != vPrevious -> TransitionsPart0.transitionBrowsingAt2
        event is StaticEnumEvent.Swap -> TransitionsPart0.transitionBrowsingAt3
        event is StaticEnumEvent.Agenda -> TransitionsPart0.transitionBrowsingAt4
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: static_enum.scxml:12 :: _machine
    override fun onEntry(state: StaticEnumState, isDefaultEntry: Boolean) {
        when (state) {
            is StaticEnumState.Browsing -> onEntryOfBrowsing()
        }
    }


    private fun onEntryOfBrowsing() {
                // SCE-MAP: static_enum.scxml:20 :: browsing :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: static_enum.scxml:12 :: _machine
    override fun onExit(state: StaticEnumState) {
        when (state) {
            is StaticEnumState.Browsing -> onExitOfBrowsing()
        }
    }


    private fun onExitOfBrowsing() {
                // SCE-MAP: static_enum.scxml:20 :: browsing :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: static_enum.scxml:12 :: _machine
    override fun executeTransitionContent(source: StaticEnumState, transitionIndex: Int) {
        when (source) {
            is StaticEnumState.Browsing -> transitionContentOfBrowsing(transitionIndex)
        }
    }


    // The content of `browsing`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfBrowsing(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfBrowsingAt0()
            1 -> transitionContentOfBrowsingAt1()
            2 -> transitionContentOfBrowsingAt2()
            3 -> transitionContentOfBrowsingAt3()
            4 -> transitionContentOfBrowsingAt4()
            else -> {}
        }
    }


    private fun transitionContentOfBrowsingAt0() {
                // SCE-MAP: static_enum.scxml:22 :: browsing :: _transition_0

            vPrevious = vLayout

            vLayout = StaticEnumViewModeEnum.DAY

            if (try { vChanges = com.sce.forge.runtime.SceChecked.add(vChanges, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfBrowsingAt1() {
                // SCE-MAP: static_enum.scxml:27 :: browsing :: _transition_1

            vPrevious = vLayout

            vLayout = StaticEnumViewModeEnum.DAY

            if (try { vChanges = com.sce.forge.runtime.SceChecked.add(vChanges, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfBrowsingAt2() {
                // SCE-MAP: static_enum.scxml:33 :: browsing :: _transition_2

            vLayout = vPrevious

            if (try { vChanges = com.sce.forge.runtime.SceChecked.add(vChanges, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfBrowsingAt3() {
                // SCE-MAP: static_enum.scxml:38 :: browsing :: _transition_3

            vPrevious = vLayout

            vLayout = if (vLayout == StaticEnumViewModeEnum.WEEK) StaticEnumViewModeEnum.MONTH else StaticEnumViewModeEnum.WEEK

            if (try { vChanges = com.sce.forge.runtime.SceChecked.add(vChanges, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }
    }

    private fun transitionContentOfBrowsingAt4() {
                // SCE-MAP: static_enum.scxml:43 :: browsing :: _transition_4

            vPrevious = vLayout

            vLayout = StaticEnumViewModeEnum.AGENDA_LIST

            if (try { vChanges = com.sce.forge.runtime.SceChecked.add(vChanges, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { true }) {
                return
            }

            println("layout: " + vLayout)
    }
}
