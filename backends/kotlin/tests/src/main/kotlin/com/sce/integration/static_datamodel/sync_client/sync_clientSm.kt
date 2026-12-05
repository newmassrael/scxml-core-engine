// SCE-GENERATED — DO NOT EDIT
// source-hash: 29d8230ba8dc79073eb8a8ab3d5a7b10b3060cf2273b75660f184c711f69143a
// source: sync_client.scxml

// GENERATED CODE — DO NOT EDIT
// Source: sce-build/tests/fixtures/static_datamodel/sync_client.scxml
// Generator: SCE Kotlin Code Generator v1.0
// SCE-MAP: sync_client.scxml:35 :: _machine

package com.sce.integration.static_datamodel.sync_client

import com.sce.runtime.*
import com.sce.generated.sync_delete_outcome.*
import com.sce.generated.sync_failure.*
import com.sce.generated.sync_retry_at.*
import com.sce.generated.sync_upload_outcome.*


// --- States (W3C SCXML 3.2) ---

sealed interface SyncClientState : State {
    data object Client : SyncClientState
    data object Deleting : SyncClientState
    data object Idle : SyncClientState
    data object Listing : SyncClientState
    data object Uploading : SyncClientState
}

// --- Events (W3C SCXML 3.12.1) ---

sealed interface SyncClientEvent : Event {
    sealed interface Error : SyncClientEvent {
        data object Execution : Error
    }
    sealed interface Sync : SyncClientEvent {
        data object Page : Sync
        sealed interface Phase : Sync {
            data object Done : Phase
        }
        data object Response : Sync
        data object Start : Sync
    }
}
// ── NL→IR Item C1 Path A: typed `_event.data` payload classes ─────────
// NL→IR Item C1 Path A (EventSchema MCU native lowering): typed
// `_event.data` payload classes for the EventSchema-imported events whose
// transition guards lowered to a native Kotlin comparison (no script engine).
// The Kotlin twin of the Rust `SyncClientPayload` enum / Go per-event payload
// structs: one data class per guarded event, carried through the queue in the
// type-erased `EventMetadata.typedPayload` and lifted into a nullable field.
// SyncClientSyncPagePayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `sync.page`. Consumers inject it via the `raiseSyncPage` seam
// on the machine — they never name this class directly.
data class SyncClientSyncPagePayload(val more: Boolean)

// SyncClientSyncResponsePayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `sync.response`. Consumers inject it via the `raiseSyncResponse` seam
// on the machine — they never name this class directly.
data class SyncClientSyncResponsePayload(val kind: UByte, val status: Int, val create: Boolean, val davError: Boolean, val now: Long, val retryAfter: Long)

// SyncClientSyncStartPayload is the NL→IR Item C1 Path A typed `_event.data`
// payload for `sync.start`. Consumers inject it via the `raiseSyncStart` seam
// on the machine — they never name this class directly.
data class SyncClientSyncStartPayload(val byToken: Boolean)


// --- State Machine (W3C SCXML) ---

class SyncClientStateMachine(
    /**
     * docs/adr/0045: the id of this machine's session (`_sessionid`), which a
     * saved state names it by and a peer addresses it by (`#_scxml_<id>`), given
     * by the host that creates it: an XML Nmtoken, refused when it is not one
     * and never replaced. Drawn (a UUID version 4) when the host gives none. A
     * child is given the id its parent derives for it, and this is not read.
     */
    sessionId: String? = null,
) : StateMachineEngine<SyncClientState, SyncClientEvent>() {

    init {
        bindRootSessionId(sessionId)
    }

    // docs/adr/0156, D17: the events whose data the document's model gives a
    // type, whose delivery's data a run trace says.
    private val sceTracedDataEvents: Set<SyncClientEvent> = setOf(
        SyncClientEvent.Sync.Page,
        SyncClientEvent.Sync.Response,
        SyncClientEvent.Sync.Start,
    )

    override fun tracesEventData(event: SyncClientEvent): Boolean = event in sceTracedDataEvents

    // ── SCE Accepted Subset §2.15: the datamodel="sce-static" variables ─────
    /** W3C SCXML 5.2: the `byToken` datamodel variable, published (`sce:direction="out"`). */
    private var vByToken: Boolean = false

    /** What the published `byToken` holds. */
    val byToken: Boolean get() = vByToken
    /** W3C SCXML 5.2: the `fullListing` datamodel variable, published (`sce:direction="out"`). */
    private var vFullListing: Boolean = true

    /** What the published `fullListing` holds. */
    val fullListing: Boolean get() = vFullListing
    /** W3C SCXML 5.2: the `outcome` datamodel variable, published (`sce:direction="out"`). */
    private var vOutcome: UByte = 0.toUByte()

    /** What the published `outcome` holds. */
    val outcome: UByte get() = vOutcome
    /** W3C SCXML 5.2: the `retryAt` datamodel variable, published (`sce:direction="out"`). */
    private var vRetryAt: Long = 0

    /** What the published `retryAt` holds. */
    val retryAt: Long get() = vRetryAt
    /** W3C SCXML 5.2: the `deleted` datamodel variable, published (`sce:direction="out"`). */
    private var vDeleted: UInt = 0.toUInt()

    /** What the published `deleted` holds. */
    val deleted: UInt get() = vDeleted
    /** W3C SCXML 5.2: the `uploaded` datamodel variable, published (`sce:direction="out"`). */
    private var vUploaded: UInt = 0.toUInt()

    /** What the published `uploaded` holds. */
    val uploaded: UInt get() = vUploaded
    /** W3C SCXML 5.2: the `discarded` datamodel variable, published (`sce:direction="out"`). */
    private var vDiscarded: UInt = 0.toUInt()

    /** What the published `discarded` holds. */
    val discarded: UInt get() = vDiscarded
    /** W3C SCXML 5.2: the `pages` datamodel variable, published (`sce:direction="out"`). */
    private var vPages: UInt = 0.toUInt()

    /** What the published `pages` holds. */
    val pages: UInt get() = vPages
    /** W3C SCXML 5.2: the `refusals` datamodel variable, published (`sce:direction="out"`). */
    private var vRefusals: UInt = 0.toUInt()

    /** What the published `refusals` holds. */
    val refusals: UInt get() = vRefusals

    /**
     * §scxml-6.4.1: the values a parent's `<param>` and `namelist` give this
     * machine's variables before it starts. A variable left `null` keeps the
     * value its `<data>` gave it.
     */
    class InvokeParams {
        var byToken: Boolean? = null
        var fullListing: Boolean? = null
        var outcome: UByte? = null
        var retryAt: Long? = null
        var deleted: UInt? = null
        var uploaded: UInt? = null
        var discarded: UInt? = null
        var pages: UInt? = null
        var refusals: UInt? = null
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
        vByToken = params.byToken ?: (false)
        vFullListing = params.fullListing ?: (true)
        vOutcome = params.outcome ?: (0.toUByte())
        vRetryAt = params.retryAt ?: (0)
        vDeleted = params.deleted ?: (0.toUInt())
        vUploaded = params.uploaded ?: (0.toUInt())
        vDiscarded = params.discarded ?: (0.toUInt())
        vPages = params.pages ?: (0.toUInt())
        vRefusals = params.refusals ?: (0.toUInt())
    }

    /** The published variables as one immutable value, in declaration order. */
    data class Data(
        val byToken: Boolean,
        val fullListing: Boolean,
        val outcome: UByte,
        val retryAt: Long,
        val deleted: UInt,
        val uploaded: UInt,
        val discarded: UInt,
        val pages: UInt,
        val refusals: UInt,
    )

    /**
     * What a host observes: the full active configuration — every active
     * state, each region of a `<parallel>` included — and the published
     * variables, taken together at a macrostep boundary. `truncated` is
     * `true` when that macrostep was stopped at the microstep ceiling, so the
     * configuration is not a stable one.
     */
    data class Snapshot(
        val configuration: Set<SyncClientState>,
        val data: Data,
        val truncated: Boolean,
    )

    private fun currentData(): Data = Data(
        byToken = vByToken,
        fullListing = vFullListing,
        outcome = vOutcome,
        retryAt = vRetryAt,
        deleted = vDeleted,
        uploaded = vUploaded,
        discarded = vDiscarded,
        pages = vPages,
        refusals = vRefusals,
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
        first = "b07ee998a49953bb6dcbd8a8f1b5201424834bdf432224e225a612af803dcbe2",
        revised = "59efa08979bdda6f4ee18d6353512b4c4be9f0964013cc38a9000088eddfdeda",
        format2First = "b07ee998a49953bb6dcbd8a8f1b5201424834bdf432224e225a612af803dcbe2",
        format2Revised = "59efa08979bdda6f4ee18d6353512b4c4be9f0964013cc38a9000088eddfdeda",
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
        variables += "byToken" to SavedValues.of(vByToken)
        variables += "fullListing" to SavedValues.of(vFullListing)
        variables += "outcome" to SavedValues.of(vOutcome)
        variables += "retryAt" to SavedValues.of(vRetryAt)
        variables += "deleted" to SavedValues.of(vDeleted)
        variables += "uploaded" to SavedValues.of(vUploaded)
        variables += "discarded" to SavedValues.of(vDiscarded)
        variables += "pages" to SavedValues.of(vPages)
        variables += "refusals" to SavedValues.of(vRefusals)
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
        vByToken = SavedValues.bool(savedGrown.variable("byToken"), "byToken")
        vFullListing = SavedValues.bool(savedGrown.variable("fullListing"), "fullListing")
        vOutcome = SavedValues.uint8(savedGrown.variable("outcome"), "outcome")
        vRetryAt = SavedValues.int64(savedGrown.variable("retryAt"), "retryAt")
        vDeleted = SavedValues.uint32(savedGrown.variable("deleted"), "deleted")
        vUploaded = SavedValues.uint32(savedGrown.variable("uploaded"), "uploaded")
        vDiscarded = SavedValues.uint32(savedGrown.variable("discarded"), "discarded")
        vPages = SavedValues.uint32(savedGrown.variable("pages"), "pages")
        vRefusals = SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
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
        SavedValues.bool(savedGrown.variable("byToken"), "byToken")
        SavedValues.bool(savedGrown.variable("fullListing"), "fullListing")
        SavedValues.uint8(savedGrown.variable("outcome"), "outcome")
        SavedValues.int64(savedGrown.variable("retryAt"), "retryAt")
        SavedValues.uint32(savedGrown.variable("deleted"), "deleted")
        SavedValues.uint32(savedGrown.variable("uploaded"), "uploaded")
        SavedValues.uint32(savedGrown.variable("discarded"), "discarded")
        SavedValues.uint32(savedGrown.variable("pages"), "pages")
        SavedValues.uint32(savedGrown.variable("refusals"), "refusals")
    }

    override fun restoreAsSession(saved: SavedState, wallNowMs: Long) = restore(saved, wallNowMs)

    // NL→IR Item C1 Path A: the current event's typed `_event.data` payload(s),
    // lifted from the dequeued event by populateTypedPayload and read by the
    // native transition guards. `null` between events / for untyped events.
    private var pendingSyncPagePayload: SyncClientSyncPagePayload? = null
    private var pendingSyncResponsePayload: SyncClientSyncResponsePayload? = null
    private var pendingSyncStartPayload: SyncClientSyncStartPayload? = null

    // NL→IR Item C1 Path A: bind the dequeued event's typed `_event.data` view
    // — from the type-erased carrier the inject seam fills, and otherwise by
    // lifting the fields out of `metadata.data`, which every other producer
    // fills. An event with neither resets the fields to null, so every typed
    // guard fails. A payload that cannot be read as this event's schema throws
    // EventPayload.Refusal, on which the engine refuses the delivery whole and
    // takes an error.execution in its place (docs/adr/0086, section 4.2). Twin
    // of the Go policy's PopulateEventMetadata + LiftTypedPayload / the C11 pop
    // loop's `sm->pending_payload = evt.payload`.
    override fun populateTypedPayload(event: SyncClientEvent, metadata: EventMetadata) {
        pendingSyncPagePayload = null
        pendingSyncResponsePayload = null
        pendingSyncStartPayload = null
        when (val tp = metadata.typedPayload) {
            is SyncClientSyncPagePayload -> pendingSyncPagePayload = tp
            is SyncClientSyncResponsePayload -> pendingSyncResponsePayload = tp
            is SyncClientSyncStartPayload -> pendingSyncStartPayload = tp
            else -> {
                // No typed carrier, so the producer was not the inject seam: read the
                // fields out of `data`, which every other producer fills.
                if (event == SyncClientEvent.Sync.Page) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingSyncPagePayload = SyncClientSyncPagePayload(fields.boolean("more"))
                } else if (event == SyncClientEvent.Sync.Response) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingSyncResponsePayload = SyncClientSyncResponsePayload(fields.uint8("kind"), fields.int32("status"), fields.boolean("create"), fields.boolean("davError"), fields.int64("now"), fields.int64("retryAfter"))
                } else if (event == SyncClientEvent.Sync.Start) {
                    val fields = EventPayload.decode(metadata.data)
                    pendingSyncStartPayload = SyncClientSyncStartPayload(fields.boolean("byToken"))
                }
            }
        }
    }

    // NL→IR Item C1 Path A: per-event typed `_event.data` inject seams.
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `sync.page` — binds the event name and the payload field values in one call.
    fun raiseSyncPage(more: Boolean) {
        send(
            SyncClientEvent.Sync.Page,
            EventMetadata(
                type = "external",
                typedPayload = SyncClientSyncPagePayload(more),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("more" to more))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `sync.response` — binds the event name and the payload field values in one call.
    fun raiseSyncResponse(kind: UByte, status: Int, create: Boolean, davError: Boolean, now: Long, retryAfter: Long) {
        send(
            SyncClientEvent.Sync.Response,
            EventMetadata(
                type = "external",
                typedPayload = SyncClientSyncResponsePayload(kind, status, create, davError, now, retryAfter),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("kind" to kind, "status" to status, "create" to create, "davError" to davError, "now" to now, "retryAfter" to retryAfter))
            )
        )
    }
    // NL→IR Item C1 Path A typed `_event.data` inject seam for
    // `sync.start` — binds the event name and the payload field values in one call.
    fun raiseSyncStart(byToken: Boolean) {
        send(
            SyncClientEvent.Sync.Start,
            EventMetadata(
                type = "external",
                typedPayload = SyncClientSyncStartPayload(byToken),
                // Both carriers are filled: the typed one a native guard reads, and
                // `data`, which is what the script engine binds `_event.data` from.
                // Filling only the first left an `<assign expr="_event.data.x">` on
                // this event reading nothing, on every backend alike.
                data = EventPayload.encode(mapOf("byToken" to byToken))
            )
        )
    }


    override val initialState: SyncClientState = SyncClientState.Idle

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

    // W3C SCXML 3.3: State hierarchy parent mapping
    override fun parentOf(state: SyncClientState): SyncClientState? = when (state) {
        is SyncClientState.Deleting -> SyncClientState.Client
        is SyncClientState.Idle -> SyncClientState.Client
        is SyncClientState.Listing -> SyncClientState.Client
        is SyncClientState.Uploading -> SyncClientState.Client
        else -> null
    }


    // W3C SCXML 3.3: a <state> with child states — exactly the states that
    // have an initial transition. A <parallel> is not compound.
    override fun isCompoundState(state: SyncClientState): Boolean = when (state) {
        is SyncClientState.Client -> true
        else -> false
    }


    // §scxml-D-getChildStates: a state's <state>, <parallel> and <final>
    // children, in document order — for a <parallel>, its regions.
    override fun childStatesOf(state: SyncClientState): List<SyncClientState> =
        childStates[state] ?: emptyList()

    // W3C SCXML 3.3: a compound state's initial transition target, as written.
    override fun initialTargetsOf(state: SyncClientState): List<EntryTarget<SyncClientState, HistoryId>> =
        initialTargets[state] ?: emptyList()

    // W3C SCXML 3.2: the target of the document's own initial transition, as
    // written.
    override val documentInitialTargets: List<EntryTarget<SyncClientState, HistoryId>>
        get() = documentInitialTargetList

    private companion object {
        val childStates: Map<SyncClientState, List<SyncClientState>> = LinkedHashMap<SyncClientState, List<SyncClientState>>().also {
            childStatesPart0(it)
        }

        private fun childStatesPart0(table: MutableMap<SyncClientState, List<SyncClientState>>) {
            table[SyncClientState.Client] = listOf(SyncClientState.Idle, SyncClientState.Deleting, SyncClientState.Uploading, SyncClientState.Listing)
        }


        val initialTargets: Map<SyncClientState, List<EntryTarget<SyncClientState, HistoryId>>> = LinkedHashMap<SyncClientState, List<EntryTarget<SyncClientState, HistoryId>>>().also {
            initialTargetsPart0(it)
        }

        private fun initialTargetsPart0(table: MutableMap<SyncClientState, List<EntryTarget<SyncClientState, HistoryId>>>) {
            table[SyncClientState.Client] = listOf(StateTarget(SyncClientState.Idle))
        }


        val documentInitialTargetList: List<EntryTarget<SyncClientState, HistoryId>> =
            listOf(StateTarget(SyncClientState.Client))
    }

    private object TransitionsPart0 {

        // W3C SCXML 3.13: client's transition 0, as the microstep reads it.
        val transitionClientAt0 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Client,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: deleting's transition 0, as the microstep reads it.
        val transitionDeletingAt0 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Deleting,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: deleting's transition 1, as the microstep reads it.
        val transitionDeletingAt1 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Deleting,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: deleting's transition 2, as the microstep reads it.
        val transitionDeletingAt2 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Deleting,
            listOf(StateTarget(SyncClientState.Idle)),
            2,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: deleting's transition 3, as the microstep reads it.
        val transitionDeletingAt3 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Deleting,
            listOf(StateTarget(SyncClientState.Uploading)),
            3,
            hasActions = false,
            isInternal = false,
        )

        // W3C SCXML 3.13: idle's transition 0, as the microstep reads it.
        val transitionIdleAt0 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Idle,
            listOf(StateTarget(SyncClientState.Deleting)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: listing's transition 0, as the microstep reads it.
        val transitionListingAt0 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Listing,
            emptyList(),
            0,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: listing's transition 1, as the microstep reads it.
        val transitionListingAt1 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Listing,
            listOf(StateTarget(SyncClientState.Idle)),
            1,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: listing's transition 2, as the microstep reads it.
        val transitionListingAt2 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Listing,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: listing's transition 3, as the microstep reads it.
        val transitionListingAt3 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Listing,
            listOf(StateTarget(SyncClientState.Idle)),
            3,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: uploading's transition 0, as the microstep reads it.
        val transitionUploadingAt0 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Uploading,
            listOf(StateTarget(SyncClientState.Idle)),
            0,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: uploading's transition 1, as the microstep reads it.
        val transitionUploadingAt1 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Uploading,
            emptyList(),
            1,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: uploading's transition 2, as the microstep reads it.
        val transitionUploadingAt2 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Uploading,
            emptyList(),
            2,
            hasActions = true,
            isInternal = true,
        )

        // W3C SCXML 3.13: uploading's transition 3, as the microstep reads it.
        val transitionUploadingAt3 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Uploading,
            listOf(StateTarget(SyncClientState.Idle)),
            3,
            hasActions = true,
            isInternal = false,
        )

        // W3C SCXML 3.13: uploading's transition 4, as the microstep reads it.
        val transitionUploadingAt4 = EnabledTransition<SyncClientState, HistoryId>(
            SyncClientState.Uploading,
            listOf(StateTarget(SyncClientState.Listing)),
            4,
            hasActions = false,
            isInternal = false,
        )
    }


    // W3C SCXML: Resolve state ID string to State object
    override fun resolveState(stateId: String): SyncClientState? = when (stateId) {
        "client" -> SyncClientState.Client
        "deleting" -> SyncClientState.Deleting
        "idle" -> SyncClientState.Idle
        "listing" -> SyncClientState.Listing
        "uploading" -> SyncClientState.Uploading
        else -> null
    }


    // W3C SCXML: Get state ID string from State object
    override fun stateIdOf(state: SyncClientState): String = when (state) {
        is SyncClientState.Client -> "client"
        is SyncClientState.Deleting -> "deleting"
        is SyncClientState.Idle -> "idle"
        is SyncClientState.Listing -> "listing"
        is SyncClientState.Uploading -> "uploading"
    }


    // W3C SCXML 3.13: Document order — entry order, and in reverse exit order
    override fun documentOrderOf(state: SyncClientState): Int = when (state) {
        is SyncClientState.Client -> 0
        is SyncClientState.Deleting -> 2
        is SyncClientState.Idle -> 1
        is SyncClientState.Listing -> 4
        is SyncClientState.Uploading -> 3
    }


    // W3C SCXML 6.4: Resolve event name to Event object (cross-SM routing)
    override fun resolveEventByName(name: String): SyncClientEvent? = when (name) {
        "error.execution" -> SyncClientEvent.Error.Execution
        "sync.page" -> SyncClientEvent.Sync.Page
        "sync.phase.done" -> SyncClientEvent.Sync.Phase.Done
        "sync.response" -> SyncClientEvent.Sync.Response
        "sync.start" -> SyncClientEvent.Sync.Start
        else -> null
    }


    // W3C SCXML 6.4: Resolve Event object to event name string
    override fun eventNameOf(event: SyncClientEvent): String? = when (event) {
        is SyncClientEvent.Error.Execution -> "error.execution"
        is SyncClientEvent.Sync.Page -> "sync.page"
        is SyncClientEvent.Sync.Phase.Done -> "sync.phase.done"
        is SyncClientEvent.Sync.Response -> "sync.response"
        is SyncClientEvent.Sync.Start -> "sync.start"
    }






    // W3C SCXML Appendix D selectTransitions, the half only this document can
    // answer: the first of `state`'s own transitions, in document order, that
    // `event` enables and whose guard holds; for `null`, its first eventless
    // transition whose guard holds. The runtime walks the atomic states and
    // their ancestors and keeps the ordered set.
    override fun firstEnabledTransition(state: SyncClientState, event: SyncClientEvent?): EnabledTransition<SyncClientState, HistoryId>? = when (state) {
        is SyncClientState.Client -> firstEnabledTransitionOfClient(state, event)
        is SyncClientState.Deleting -> firstEnabledTransitionOfDeleting(state, event)
        is SyncClientState.Idle -> firstEnabledTransitionOfIdle(state, event)
        is SyncClientState.Listing -> firstEnabledTransitionOfListing(state, event)
        is SyncClientState.Uploading -> firstEnabledTransitionOfUploading(state, event)
    }


    // client's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfClient(state: SyncClientState, event: SyncClientEvent?): EnabledTransition<SyncClientState, HistoryId>? = when {
        event is SyncClientEvent.Error.Execution -> TransitionsPart0.transitionClientAt0
        else -> null
    }


    // deleting's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfDeleting(state: SyncClientState, event: SyncClientEvent?): EnabledTransition<SyncClientState, HistoryId>? = when {
        event is SyncClientEvent.Sync.Response && pendingSyncResponsePayload != null && ((try { com.sce.forge.runtime.SceChecked.take(syncDeleteOutcome(pendingSyncResponsePayload!!.kind, pendingSyncResponsePayload!!.status)) == 0.toUByte() } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<transition cond='DeleteOutcome(_event.data.kind, _event.data.status) === 0'>: an integer operation overflowed or failed"); false })) -> TransitionsPart0.transitionDeletingAt0
        event is SyncClientEvent.Sync.Response && pendingSyncResponsePayload != null && ((try { com.sce.forge.runtime.SceChecked.take(syncDeleteOutcome(pendingSyncResponsePayload!!.kind, pendingSyncResponsePayload!!.status)) == 1.toUByte() } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<transition cond='DeleteOutcome(_event.data.kind, _event.data.status) === 1'>: an integer operation overflowed or failed"); false })) -> TransitionsPart0.transitionDeletingAt1
        event is SyncClientEvent.Sync.Response -> TransitionsPart0.transitionDeletingAt2
        event is SyncClientEvent.Sync.Phase.Done -> TransitionsPart0.transitionDeletingAt3
        else -> null
    }


    // idle's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfIdle(state: SyncClientState, event: SyncClientEvent?): EnabledTransition<SyncClientState, HistoryId>? = when {
        event is SyncClientEvent.Sync.Start -> TransitionsPart0.transitionIdleAt0
        else -> null
    }


    // listing's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfListing(state: SyncClientState, event: SyncClientEvent?): EnabledTransition<SyncClientState, HistoryId>? = when {
        event is SyncClientEvent.Sync.Page && pendingSyncPagePayload != null && (pendingSyncPagePayload!!.more) -> TransitionsPart0.transitionListingAt0
        event is SyncClientEvent.Sync.Page -> TransitionsPart0.transitionListingAt1
        event is SyncClientEvent.Sync.Response && pendingSyncResponsePayload != null && (vByToken && pendingSyncResponsePayload!!.kind == 4.toUByte() && pendingSyncResponsePayload!!.davError && (pendingSyncResponsePayload!!.status == 403 || pendingSyncResponsePayload!!.status == 409)) -> TransitionsPart0.transitionListingAt2
        event is SyncClientEvent.Sync.Response -> TransitionsPart0.transitionListingAt3
        else -> null
    }


    // uploading's own transitions, in document order.
    @Suppress("UNUSED_PARAMETER") private fun firstEnabledTransitionOfUploading(state: SyncClientState, event: SyncClientEvent?): EnabledTransition<SyncClientState, HistoryId>? = when {
        event is SyncClientEvent.Sync.Response && pendingSyncResponsePayload != null && (pendingSyncResponsePayload!!.kind != 4.toUByte()) -> TransitionsPart0.transitionUploadingAt0
        event is SyncClientEvent.Sync.Response && pendingSyncResponsePayload != null && ((try { com.sce.forge.runtime.SceChecked.take(syncUploadOutcome(pendingSyncResponsePayload!!.create, pendingSyncResponsePayload!!.status, pendingSyncResponsePayload!!.davError)) == 0.toUByte() } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<transition cond='UploadOutcome(_event.data.create, _event.data.status, _event.data.davError) === 0'>: an integer operation overflowed or failed"); false })) -> TransitionsPart0.transitionUploadingAt1
        event is SyncClientEvent.Sync.Response && pendingSyncResponsePayload != null && ((try { com.sce.forge.runtime.SceChecked.take(syncUploadOutcome(pendingSyncResponsePayload!!.create, pendingSyncResponsePayload!!.status, pendingSyncResponsePayload!!.davError)) == 1.toUByte() } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<transition cond='UploadOutcome(_event.data.create, _event.data.status, _event.data.davError) === 1'>: an integer operation overflowed or failed"); false })) -> TransitionsPart0.transitionUploadingAt2
        event is SyncClientEvent.Sync.Response -> TransitionsPart0.transitionUploadingAt3
        event is SyncClientEvent.Sync.Phase.Done -> TransitionsPart0.transitionUploadingAt4
        else -> null
    }





    // Entry Actions (W3C SCXML 3.8)
    // SCE-MAP: sync_client.scxml:35 :: _machine
    override fun onEntry(state: SyncClientState, isDefaultEntry: Boolean) {
        when (state) {
            is SyncClientState.Client -> onEntryOfClient()
            is SyncClientState.Deleting -> onEntryOfDeleting()
            is SyncClientState.Idle -> onEntryOfIdle()
            is SyncClientState.Listing -> onEntryOfListing()
            is SyncClientState.Uploading -> onEntryOfUploading()
        }
    }


    private fun onEntryOfClient() {
                // SCE-MAP: sync_client.scxml:56 :: client :: _state_body
    }

    private fun onEntryOfDeleting() {
                // SCE-MAP: sync_client.scxml:68 :: deleting :: _state_body
    }

    private fun onEntryOfIdle() {
                // SCE-MAP: sync_client.scxml:57 :: idle :: _state_body
    }

    private fun onEntryOfListing() {
                // SCE-MAP: sync_client.scxml:116 :: listing :: _state_body
    }

    private fun onEntryOfUploading() {
                // SCE-MAP: sync_client.scxml:88 :: uploading :: _state_body
    }

    // Exit Actions (W3C SCXML 3.9)
    // SCE-MAP: sync_client.scxml:35 :: _machine
    override fun onExit(state: SyncClientState) {
        when (state) {
            is SyncClientState.Client -> onExitOfClient()
            is SyncClientState.Deleting -> onExitOfDeleting()
            is SyncClientState.Idle -> onExitOfIdle()
            is SyncClientState.Listing -> onExitOfListing()
            is SyncClientState.Uploading -> onExitOfUploading()
        }
    }


    private fun onExitOfClient() {
                // SCE-MAP: sync_client.scxml:56 :: client :: _state_body
    }

    private fun onExitOfDeleting() {
                // SCE-MAP: sync_client.scxml:68 :: deleting :: _state_body
    }

    private fun onExitOfIdle() {
                // SCE-MAP: sync_client.scxml:57 :: idle :: _state_body
    }

    private fun onExitOfListing() {
                // SCE-MAP: sync_client.scxml:116 :: listing :: _state_body
    }

    private fun onExitOfUploading() {
                // SCE-MAP: sync_client.scxml:88 :: uploading :: _state_body
    }



    // Transition Content (W3C SCXML 3.13)
    // SCE-MAP: sync_client.scxml:35 :: _machine
    override fun executeTransitionContent(source: SyncClientState, transitionIndex: Int) {
        when (source) {
            is SyncClientState.Client -> transitionContentOfClient(transitionIndex)
            is SyncClientState.Deleting -> transitionContentOfDeleting(transitionIndex)
            is SyncClientState.Idle -> transitionContentOfIdle(transitionIndex)
            is SyncClientState.Listing -> transitionContentOfListing(transitionIndex)
            is SyncClientState.Uploading -> transitionContentOfUploading(transitionIndex)
        }
    }


    // The content of `client`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfClient(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfClientAt0()
            else -> {}
        }
    }


    private fun transitionContentOfClientAt0() {
                // SCE-MAP: sync_client.scxml:141 :: client :: _transition_0

            if (try { vRefusals = com.sce.forge.runtime.SceChecked.add(vRefusals, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='refusals'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    // The content of `deleting`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfDeleting(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfDeletingAt0()
            1 -> transitionContentOfDeletingAt1()
            2 -> transitionContentOfDeletingAt2()
            else -> {}
        }
    }


    private fun transitionContentOfDeletingAt0() {
                // SCE-MAP: sync_client.scxml:69 :: deleting :: _transition_0

            if (try { vDeleted = com.sce.forge.runtime.SceChecked.add(vDeleted, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='deleted'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfDeletingAt1() {
                // SCE-MAP: sync_client.scxml:75 :: deleting :: _transition_1

            vFullListing = true

            vByToken = false
    }

    private fun transitionContentOfDeletingAt2() {
                // SCE-MAP: sync_client.scxml:80 :: deleting :: _transition_2
                if (pendingSyncResponsePayload == null) {
                    return
                }

            if (try { vOutcome = com.sce.forge.runtime.SceChecked.take(syncFailure(pendingSyncResponsePayload!!.kind, pendingSyncResponsePayload!!.status)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='outcome'>: an integer operation overflowed or failed"); true }) {
                return
            }

            if (try { vRetryAt = com.sce.forge.runtime.SceChecked.take(syncRetryAt(vRetryAt, pendingSyncResponsePayload!!.kind, pendingSyncResponsePayload!!.status, pendingSyncResponsePayload!!.now, pendingSyncResponsePayload!!.retryAfter)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='retryAt'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    // The content of `idle`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfIdle(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfIdleAt0()
            else -> {}
        }
    }


    private fun transitionContentOfIdleAt0() {
                // SCE-MAP: sync_client.scxml:58 :: idle :: _transition_0
                if (pendingSyncStartPayload == null) {
                    return
                }

            vByToken = pendingSyncStartPayload!!.byToken && !vFullListing

            vOutcome = 0.toUByte()

            vDeleted = 0.toUInt()

            vUploaded = 0.toUInt()

            vDiscarded = 0.toUInt()

            vPages = 0.toUInt()
    }

    // The content of `listing`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfListing(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfListingAt0()
            1 -> transitionContentOfListingAt1()
            2 -> transitionContentOfListingAt2()
            3 -> transitionContentOfListingAt3()
            else -> {}
        }
    }


    private fun transitionContentOfListingAt0() {
                // SCE-MAP: sync_client.scxml:117 :: listing :: _transition_0

            if (try { vPages = com.sce.forge.runtime.SceChecked.add(vPages, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='pages'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfListingAt1() {
                // SCE-MAP: sync_client.scxml:122 :: listing :: _transition_1

            if (try { vPages = com.sce.forge.runtime.SceChecked.add(vPages, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='pages'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vFullListing = false
    }

    private fun transitionContentOfListingAt2() {
                // SCE-MAP: sync_client.scxml:127 :: listing :: _transition_2

            vByToken = false
    }

    private fun transitionContentOfListingAt3() {
                // SCE-MAP: sync_client.scxml:132 :: listing :: _transition_3
                if (pendingSyncResponsePayload == null) {
                    return
                }

            if (try { vOutcome = com.sce.forge.runtime.SceChecked.take(syncFailure(pendingSyncResponsePayload!!.kind, pendingSyncResponsePayload!!.status)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='outcome'>: an integer operation overflowed or failed"); true }) {
                return
            }

            if (try { vRetryAt = com.sce.forge.runtime.SceChecked.take(syncRetryAt(vRetryAt, pendingSyncResponsePayload!!.kind, pendingSyncResponsePayload!!.status, pendingSyncResponsePayload!!.now, pendingSyncResponsePayload!!.retryAfter)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='retryAt'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    // The content of `uploading`'s own transitions, by the index the
    // selection answered with. A transition without content is never
    // dispatched here — the microstep asks only for transitions that carry
    // some — so the remaining indices are unreachable, which is what an empty
    // `else` says.
    private fun transitionContentOfUploading(transitionIndex: Int) {
        when (transitionIndex) {
            0 -> transitionContentOfUploadingAt0()
            1 -> transitionContentOfUploadingAt1()
            2 -> transitionContentOfUploadingAt2()
            3 -> transitionContentOfUploadingAt3()
            else -> {}
        }
    }


    private fun transitionContentOfUploadingAt0() {
                // SCE-MAP: sync_client.scxml:91 :: uploading :: _transition_0
                if (pendingSyncResponsePayload == null) {
                    return
                }

            if (try { vOutcome = com.sce.forge.runtime.SceChecked.take(syncFailure(pendingSyncResponsePayload!!.kind, pendingSyncResponsePayload!!.status)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='outcome'>: an integer operation overflowed or failed"); true }) {
                return
            }

            if (try { vRetryAt = com.sce.forge.runtime.SceChecked.take(syncRetryAt(vRetryAt, pendingSyncResponsePayload!!.kind, pendingSyncResponsePayload!!.status, pendingSyncResponsePayload!!.now, pendingSyncResponsePayload!!.retryAfter)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='retryAt'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfUploadingAt1() {
                // SCE-MAP: sync_client.scxml:96 :: uploading :: _transition_1

            if (try { vUploaded = com.sce.forge.runtime.SceChecked.add(vUploaded, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='uploaded'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }

    private fun transitionContentOfUploadingAt2() {
                // SCE-MAP: sync_client.scxml:101 :: uploading :: _transition_2

            if (try { vDiscarded = com.sce.forge.runtime.SceChecked.add(vDiscarded, 1.toUInt()); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='discarded'>: an integer operation overflowed or failed"); true }) {
                return
            }

            vFullListing = true

            vByToken = false
    }

    private fun transitionContentOfUploadingAt3() {
                // SCE-MAP: sync_client.scxml:108 :: uploading :: _transition_3
                if (pendingSyncResponsePayload == null) {
                    return
                }

            if (try { vOutcome = com.sce.forge.runtime.SceChecked.take(syncFailure(4.toUByte(), pendingSyncResponsePayload!!.status)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='outcome'>: an integer operation overflowed or failed"); true }) {
                return
            }

            if (try { vRetryAt = com.sce.forge.runtime.SceChecked.take(syncRetryAt(vRetryAt, 4.toUByte(), pendingSyncResponsePayload!!.status, pendingSyncResponsePayload!!.now, pendingSyncResponsePayload!!.retryAfter)); false } catch (_: com.sce.forge.runtime.AlgorithmFailure) { raisePlatformError(SyncClientEvent.Error.Execution, ErrorReason.EXPRESSION_FAILED, "<assign location='retryAt'>: an integer operation overflowed or failed"); true }) {
                return
            }
    }
}
