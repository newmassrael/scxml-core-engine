// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Kotlin Runtime — Abstract state machine engine

package com.sce.runtime

import kotlin.concurrent.atomics.AtomicLong
import kotlin.concurrent.atomics.ExperimentalAtomicApi
import kotlin.concurrent.atomics.incrementAndFetch
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.ChannelResult
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.selects.onTimeout
import kotlinx.coroutines.selects.select
import kotlinx.coroutines.yield

// Process-wide counter for scriptSessionId allocation. Using hashCode() here
// would collide across instances (32-bit identity hash has no uniqueness
// guarantee), causing sibling StateMachineEngine instances to share the same
// script-engine session and clobber each other's datamodel variables.
@OptIn(ExperimentalAtomicApi::class)
private val scriptSessionIdCounter = AtomicLong(0)

/**
 * §scxml-6.3.1: what every `done.invoke.<id>` begins with, spelled once so
 * building the name and recognising it cannot disagree.
 */
const val DONE_INVOKE_PREFIX = "done.invoke."

/**
 * §scxml-3.12.1: the generic completion descriptor. A document that names no
 * specific `done.invoke.<id>` matches every completion through it.
 */
const val DONE_INVOKE_EVENT = "done.invoke"

/**
 * The event an invocation that did not finish raises instead of its
 * completion — a host-run invocation past its [HOST_INVOKE_DEADLINE_PARAM] —
 * named the way `sce:mesh-rpc` names a request that ran out of time
 * (SCE_MESH.md §9.5), so a document handles the two alike. Specific form:
 * `error.invoke.<id>`.
 */
const val ERROR_INVOKE_PREFIX = "error.invoke."

/**
 * The generic form of [ERROR_INVOKE_PREFIX], for a document that names no
 * specific `error.invoke.<id>` — as [DONE_INVOKE_EVENT] is for a completion.
 */
const val ERROR_INVOKE_EVENT = "error.invoke"

/**
 * The reserved `<param>` a host-run `<invoke>` names its deadline with, in
 * milliseconds. The engine reads it and does not hand it to the host: past the
 * deadline, an invocation still running is cancelled and the document receives
 * `error.invoke.<id>` instead of its completion. A neutral name rather than
 * `sce:mesh-rpc`'s `_mesh_deadline_ms`, so the two invoke types converge on one
 * spelling.
 */
const val HOST_INVOKE_DEADLINE_PARAM = "_sce_deadline_ms"

/**
 * Read the text of a [HOST_INVOKE_DEADLINE_PARAM] value as milliseconds.
 *
 * One or more ASCII digits, optionally followed by `.` and one or more `0` — a
 * `<param expr>` reaches the request as the text of its value, and a script
 * engine may render a whole number `5000.0` — within a signed 64-bit count.
 * Anything else is `null`: no sign, no whitespace, no exponent, no digit
 * separator.
 *
 * Spelled out rather than left to `toLongOrNull`/`toDoubleOrNull`, because
 * every runtime implements it and the languages' number parsers disagree; the
 * table they are all held to is
 * `sce-build/tests/fixtures/host_processor/host_invoke_deadline_values.json`.
 */
fun parseHostInvokeDeadlineMs(written: String): Long? {
    val dot = written.indexOf('.')
    val whole = if (dot < 0) written else written.substring(0, dot)
    if (whole.isEmpty() || whole.any { it !in '0'..'9' }) return null
    if (dot >= 0) {
        val fraction = written.substring(dot + 1)
        if (fraction.isEmpty() || fraction.any { it != '0' }) return null
    }
    // All ASCII digits, so the only way this fails is a value past Long.MAX_VALUE.
    return whole.toLongOrNull()
}

/**
 * The prefix SCE keeps for the Event I/O Processors and invoke types it defines
 * itself: [MESH_PROCESSOR_TYPE] and `sce:mesh-rpc`.
 *
 * §scxml-6.2.5 leaves the processor set open to the platform, and SCE shares
 * that namespace with its host. A host registering a handler under `sce:` would
 * not add a processor but replace one of SCE's, with nothing on the wire saying
 * so — so registration refuses it, as the build refuses the same declaration
 * (`cli/reserved-host-type`).
 */
const val RESERVED_TYPE_PREFIX = "sce:"

/**
 * The `<send type>` a Mesh send is lowered to on every backend whose Mesh
 * router the host registers — see [StateMachineEngine.registerMeshRouter].
 */
const val MESH_PROCESSOR_TYPE = "sce:mesh"

/**
 * The `<invoke type>` a Mesh request/reply is: SCE_MESH.md §mesh-9.5's
 * `sce:mesh-rpc`, run by the host's Mesh router like any host-run invoke —
 * see [StateMachineEngine.registerMeshRpcInvoker].
 */
const val MESH_RPC_INVOKE_TYPE = "sce:mesh-rpc"

/**
 * Whether a host may not register [processorType]: it starts with
 * [RESERVED_TYPE_PREFIX], spelled exactly.
 *
 * The Kotlin copy of the rule the build applies to a declaration. Every copy
 * reads `sce-build/tests/fixtures/host_processor/reserved_type_cases.json`, so a
 * type one of them refuses is one they all refuse.
 */
fun isReservedType(processorType: String): Boolean = processorType.startsWith(RESERVED_TYPE_PREFIX)

/**
 * Refuse a registration under [RESERVED_TYPE_PREFIX] with
 * [IllegalArgumentException], naming the call and the type — the refusal both
 * registrations share.
 */
private fun refuseReservedType(call: String, processorType: String) {
    require(!isReservedType(processorType)) {
        "$call(\"$processorType\"): the `$RESERVED_TYPE_PREFIX` prefix is reserved for the " +
            "processors SCE defines itself; register a Mesh router with registerMeshRouter and " +
            "registerMeshRpcInvoker, and give a host type another prefix, such as `x-`"
    }
}

/** What became of a `<send>` handed to [StateMachineEngine.sendToTarget]. */
enum class TargetSendOutcome {
    /** Delivered, or scheduled to be when its delay elapses. */
    SENT,
    /** The value is not a target: the caller raises error.execution (§scxml-6.2.4). */
    UNSUPPORTED,
    /** Nothing the value names is there: the caller raises error.communication (§scxml-C-1). */
    UNREACHABLE,
}

/**
 * §scxml-5.10: Event metadata for _event system variable.
 *
 * Carries type, data, sendid, origin, origintype, and invokeid
 * alongside events through the processing pipeline.
 */
data class EventMetadata(
    val data: String = "",
    val type: String = "external",
    val sendId: String = "",
    // `_event.origin` and `_event.origintype`, the reply address the processor
    // that delivered the event wrote, as one value (docs/adr/0090). `null` for
    // an event no processor stamped, which reads both fields as the empty
    // string.
    val origin: EventOrigin? = null,
    // The id of the session that sent the event, written by the processor that
    // delivered it from that session: the SCXML Event I/O Processor for a local
    // session, the Mesh transport for a remote child or parent (SCE_MESH.md,
    // Child Sessions in Mesh); `null` for any other sender (docs/adr/0090).
    // This runtime's Mesh transport delivers only peers, so here the SCXML
    // processor is the one that writes it. Not an `_event` field: `<finalize>`
    // finds the invocation an event came from by it
    // ([executeFinalizeForChildEvent]), and nothing reads the origin's address
    // to find a session.
    val sender: String? = null,
    val invokeId: String = "",
    // §scxml-6.4: the token of the host-run invocation this event completes,
    // set only by `completeHostInvoke` after it confirmed the invocation was
    // still running. A host invoke's `done.invoke.<id>` that arrives without
    // one did not come through that check, so the engine refuses it. Not
    // script-visible: `_event` has no field for it.
    val hostInvokeToken: Long? = null,
    // NL→IR Item C1 Path A (EventSchema MCU native lowering): the type-erased
    // typed `_event.data` payload carrier. For an event whose imported
    // EventSchema lowered a transition guard to a native comparison, the
    // generated per-event inject seam packs the typed payload data class here;
    // the generated `populateTypedPayload` override lifts it back into a typed
    // policy field the native guard reads. `null` for every untyped event, so
    // the script-engine baseline is byte-unchanged. The Kotlin twin of the Go
    // `EventMetadata.TypedPayload any` / C++ `EventWithMetadata.typedPayload`.
    val typedPayload: Any? = null,
    // §scxml-5.10: `_event.name` is the name an event ARRIVED under. The event is
    // carried as the member of a name the document writes, and §scxml-3.12.1 lets
    // `request.new` take a transition on `request`, so the member alone loses the
    // longer name. Set by a door that resolved a name through a prefix; empty
    // means the member's own name IS the name, which is every event the document
    // itself raises or sends. The Kotlin twin of the Rust `EventMetadata.name`.
    val name: String = "",
) {
    companion object {
        val EMPTY = EventMetadata()
        fun internal() = EventMetadata(type = "internal")

        /**
         * §scxml-5.10: an internal event carrying `_event.data`.
         *
         * `<send target="#_internal">` with `<param>` children queues a
         * payload exactly as an external send does; without this the
         * generated code had no way to attach one and dropped the params
         * silently. Mirrors the [platform] pair above.
         */
        fun internal(data: String) = EventMetadata(type = "internal", data = data)
        fun platform() = EventMetadata(type = "platform")
        fun platform(data: String) = EventMetadata(type = "platform", data = data)

        /**
         * An external event, with the [origin] the processor that delivers it
         * names in its own terms, or none (docs/adr/0090, section 3): nothing is
         * filled in for an event whose deliverer names no party, neither an
         * address nor the SCXML processor's type.
         */
        fun external(
            sendId: String = "",
            origin: EventOrigin? = null,
            data: String = ""
        ) = EventMetadata(
            type = "external",
            sendId = sendId,
            origin = origin,
            data = data
        )

        /**
         * The external event the session [sender] sends, with the
         * pair the SCXML Event I/O Processor writes for it — its type and the
         * location the sender publishes ([IoProcessors.scxmlOrigin]) — and the
         * sender's id beside it (docs/adr/0090, section 2). A machine that holds
         * no session id ([sender] empty or `null`) sends an event with no origin.
         */
        fun sentBy(sender: String?, sendId: String = "", data: String = ""): EventMetadata {
            val id = sender?.ifEmpty { null }
            return EventMetadata(
                type = "external",
                sendId = sendId,
                origin = IoProcessors.scxmlOriginOf(id),
                sender = id,
                data = data,
            )
        }
    }
}

/**
 * Abstract base class for generated SCXML state machines.
 *
 * Provides the event processing loop, state observation via StateFlow,
 * and transition history via SharedFlow. Generated code answers what only the
 * document knows — its structure ([parentOf], [childStatesOf],
 * [initialTargetsOf], the `<history>` tables), which of a state's transitions
 * an event enables ([firstEnabledTransition]), and what entering and exiting a
 * state and running a transition's content do ([onEntry], [onExit],
 * [executeTransitionContent], [executeHistoryDefaultContent]).
 *
 * Threading: the rule is ARCHITECTURE.md "Engine Threading" (docs/adr/0084).
 * This engine's owner is the thread that drives it in the synchronous mode
 * ([initialize], [enterAt] or a restore records it), and in the coroutine mode
 * ([start]) its own loop, which runs on [Dispatchers.Default] holding the
 * engine's macrostep lock. Its owner-thread operations are [tick],
 * [advanceTimeUs] and [advanceTimeMs], raising an external event ([send], [sendEventByName]),
 * ending or cancelling a host-run invocation ([completeHostInvoke],
 * [failHostInvoke], [completeHostInvokeIn], [failHostInvokeIn],
 * [cancelHostInvoke]) and applying a Mesh delivery ([applyMeshCalls],
 * [applyMeshCall]); one called from another thread fails and names [inbox],
 * the handle another thread uses instead. In the coroutine mode [send] and
 * [sendEventByName] called off the loop are that inbox's post of an external
 * event, which they always were there. State is observed through
 * [currentState] (a StateFlow) from any thread.
 *
 * W3C SCXML Appendix D: the microstep — selection, conflict removal, the exit
 * and entry sets — is [Microstep]'s, the one transcription every machine
 * shares. This class runs the main event loop around it and owns the
 * configuration and what each `<history>` recorded.
 *
 * @param S State sealed interface type
 * @param E Event sealed interface type
 */
/**
 * How many links an `error.*` chain may have before the engine stops feeding
 * it — see [StateMachineEngine.errorCascadeEvents].
 *
 * §scxml-3.12.2 says what to do with an error event nothing matches. It does
 * not say what to do when something *does* match it and that handler fails
 * too: the failure raises the same error, the same transition answers it, and
 * the machine has no way out. Nothing in the specification bounds that, so the
 * number is this engine's to choose, and it is the same hundred
 * [StateMachineEngine.drainEventlessAndInternal] already uses for the sibling
 * case of a macrostep that cannot finish.
 *
 * A hundred links is far past any repair strategy a document plausibly spells
 * (a handler that tries a fallback, then a second one, is three) and far short
 * of a number a host would wait through: measured 2026-08-19, the Python
 * engine ran 37,000 links a second on a two-line document, so an unattended
 * supervisor did not hang — it burned a core until it was killed.
 */
private const val MAX_ERROR_CASCADE_DEPTH = 100

/**
 * How many microsteps one macrostep may take before this engine stops taking
 * them — see [StateMachineEngine.truncatedMacrosteps].
 *
 * The specification defines a macrostep as a chain of microsteps ending in a
 * configuration where nothing is enabled by NULL and the internal queue is
 * empty, and its Principles and Constraints say in as many words that such a
 * chain need not exist: "A microstep always terminates. A macrostep may not. A
 * macrostep that does not terminate may be said to consist of an infinitely
 * long sequence of microsteps. This is currently allowed."
 *
 * So the ceiling is not conformance — it is this engine declining a document
 * the specification permits, which is exactly why the decline has to be
 * visible.
 *
 * One budget for the whole inner loop, not one per branch. An earlier draft
 * here budgeted the two branches separately, on the argument that an internal
 * `<raise>` chain is a different document from an eventless cycle. It is — but
 * a document that alternates the two is a third, and separate budgets are what
 * let that one past both: each branch keeps finding its own counter unspent.
 * Appendix D takes a microstep on an eventless transition *or* on an internal
 * event inside one loop, and the ceiling belongs where the loop is.
 *
 * Ten times [MAX_ERROR_CASCADE_DEPTH], and deliberately not equal to it. This
 * is the backstop; the cascade ceiling is a diagnostic that names the error a
 * handler keeps failing on, and a backstop that fires first makes that
 * diagnostic unreachable. Measured 2026-08-20: with both at a hundred, a
 * handler that raises one event of its own per link — two microsteps a link,
 * which is what a document that logs before it fails looks like — was cut at
 * fifty links by this ceiling and [errorCascadeEvents] never moved. The factor
 * of ten is the headroom that keeps the specific report reachable for a handler
 * raising up to eight events a link; a busier one is cut here instead, which is
 * coarser but still reported.
 */
private const val MAX_MACROSTEP_MICROSTEPS = 1000

/**
 * How many external events one invocation of the main event loop may take off
 * the queue before this engine hands control back — see
 * [StateMachineEngine.truncatedEventChains] and ARCHITECTURE.md "External-Event
 * Budget", the contract every engine here holds.
 *
 * A machine that answers an event by sending itself the next one, with no
 * target, never lets the external queue empty. Every macrostep of it ends, so
 * [MAX_MACROSTEP_MICROSTEPS] never applies, and the loop takes the next event
 * whenever the queue is not empty: the host call that drove it did not return.
 * §scxml-3.13 lets a macrostep fail to end and says nothing of a chain of
 * macrosteps, so, as with the microstep ceiling, the number is this engine's to
 * choose and the decline has to be visible.
 *
 * The default is the one the contract states: three orders of magnitude above
 * the longest invocation measured over the authoring suite (6 external events).
 * It is a margin and not a proof, and a host that hands a machine a backlog it
 * means to work through in one call can choose another
 * ([StateMachineEngine.setMaxExternalEventsPerCall]).
 */
private const val DEFAULT_MAX_EXTERNAL_EVENTS_PER_CALL = 10_000

/**
 * What the id of a `<send>` the document wrote none for begins with: the build
 * names the element `__send_<n>` (`SCXMLParser::send_counter`), once, whatever the
 * number of times it runs.
 */
private const val BUILD_SEND_ID_PREFIX = "__send_"

abstract class StateMachineEngine<S : State, E : Event>(
    protected val scriptEngine: ScxmlScriptEngine? = null
) {

    // --- Script Engine Session (§scxml-B-1) ---

    /**
     * Session ID for script engine scope isolation. Volatile because a thread
     * posting to the tree reads it ([identityAsPostedTo]).
     */
    @Volatile
    protected var scriptSessionId: String? = null
        private set

    /**
     * Whether this machine's script session is established: set by
     * [makeScriptSession] once every step succeeded, and cleared when the
     * session is released. A session is made once, at the start, and what runs
     * after the start reads it ([assertScriptSession]); nothing makes one
     * lazily (docs/adr/0096).
     */
    protected var scriptEngineInitialized: Boolean = false
        private set

    /**
     * §scxml-C-2-3: inbound BasicHTTP endpoint serving this machine.
     *
     * The address belongs to the deployment — whoever runs the HTTP listener
     * chooses where it listens — so the engine takes it from here rather than
     * guessing one, and publishes it as the processor's 'location' in
     * `_ioprocessors`. Leaving it empty means no BasicHTTP endpoint serves the
     * session, and no entry is published.
     *
     * Must be set before the machine starts, since `_ioprocessors` is bound
     * once, when the start establishes the script session.
     */
    var basicHttpAccessUri: String = ""

    /**
     * The id a parent gave this session where it built it ([adoptChild];
     * docs/adr/0045): the parent's own id and the id of the start,
     * `<parent>.<invokeid>`, so a child's id comes from the tree alone and is
     * the text every backend writes. `null` for a session a host started.
     * Volatile, as the other parts of the id are, for [identityAsPostedTo].
     */
    @Volatile
    private var assignedSessionId: String? = null

    /**
     * The incarnation a parent gave this session where it built it ([adoptChild]):
     * its root's, which every session of a tree holds (docs/adr/0150, D6), `null`
     * for a tree whose root holds none. Read only for a session whose
     * [assignedSessionId] is set.
     */
    @Volatile
    private var assignedIncarnation: Incarnation? = null

    /**
     * This session's id as the events it sends carry it ([EventMetadata.sender],
     * and its location as their origin) and as a parent tells its children apart
     * by it: the script engine's session
     * when there is one, which a child's own id names, else the id its parent
     * gave it, else the empty text (a machine a host started that runs no
     * script engine, as a `sce-static` one).
     */
    private val sessionIdentity: String
        get() = scriptSessionId ?: boundSessionIdentity() ?: ""

    /**
     * Whether this machine is a `datamodel="sce-static"` one, whose root session
     * has an id bound when it is created (docs/adr/0045, "Questions the owner
     * answered" 2), and what that id is once it is given, drawn or restored.
     * Volatile for [identityAsPostedTo].
     */
    @Volatile
    private var bindsRootSessionId = false

    @Volatile
    private var rootSessionId: String? = null

    /**
     * The incarnation of this root session (docs/adr/0150, D6), and whether it is
     * settled: given or drawn with the id, or bound by a restore, which binds
     * `null` for a tree saved before format 5. Volatile, as the id is.
     */
    @Volatile
    private var rootIncarnation: Incarnation? = null

    @Volatile
    private var rootIncarnationSettled = false

    /**
     * Make this a machine whose root session has an id of its own, never empty
     * (docs/adr/0045): [given] by the host when it creates the machine, which is
     * held to the XML Nmtoken production and refused, not replaced, when it is
     * not one, or else drawn, a UUID version 4, when the id is first read. Called
     * by the generated constructor of a `sce-static` machine. A child is given
     * the id its parent derives for it ([adoptChild]) and this one is not used.
     *
     * The root's incarnation (docs/adr/0150, D6) is [givenIncarnation] when the
     * host gives one, as a host that draws its own or a test that holds a saved
     * text does, and is otherwise drawn from the platform's randomness with the
     * id: now, for an id the host gave, or when the id is drawn.
     *
     * @throws IllegalArgumentException when [given] is not an Nmtoken.
     */
    protected fun bindRootSessionId(given: String?, givenIncarnation: Incarnation? = null) {
        bindsRootSessionId = true
        if (givenIncarnation != null) {
            rootIncarnation = givenIncarnation
            rootIncarnationSettled = true
        }
        if (given == null) return
        SessionId.refusalOf(given)?.let { throw IllegalArgumentException(it) }
        rootSessionId = given
        if (!rootIncarnationSettled) {
            rootIncarnation = Incarnation.drawn()
            rootIncarnationSettled = true
        }
    }

    /**
     * The incarnation of this session's root (docs/adr/0150, D6), which the
     * identity of every host-run invocation of the tree carries and a saved state
     * holds: the one a parent gave a child, the one a root was given, drew or was
     * restored with, `null` for a tree saved before format 5 and for a machine
     * that binds no root id (one that is not a `sce-static` one).
     */
    val incarnation: Incarnation?
        get() = when {
            assignedSessionId != null -> assignedIncarnation
            bindsRootSessionId -> {
                if (!rootIncarnationSettled) {
                    rootIncarnation = Incarnation.drawn()
                    rootIncarnationSettled = true
                }
                rootIncarnation
            }
            else -> null
        }

    /**
     * The id this session was given, or drawn for a `sce-static` root, or `null`
     * for a machine that has none to bind (every machine that is not a
     * `sce-static` one, whose script session is named by the engine).
     */
    private fun boundSessionIdentity(): String? =
        assignedSessionId ?: if (bindsRootSessionId) {
            rootSessionId ?: SessionId.drawn().also { rootSessionId = it }
        } else {
            null
        }

    /**
     * [sessionIdentity] as a thread posting to the tree reads it
     * ([sessionPostedTo]): the id this session has, or `null` for a `sce-static`
     * root that has drawn none yet, which nothing can have named. It draws none,
     * since a draw is the owner's.
     */
    private fun identityAsPostedTo(): String? =
        scriptSessionId ?: assignedSessionId ?: if (bindsRootSessionId) rootSessionId else ""

    /**
     * This session's id, the value of `_sessionid` (§scxml-5.10): the one a
     * peer addresses it by (`#_scxml_<id>`), a saved state carries, and every
     * child's id is derived from.
     */
    val sessionId: String get() = sessionIdentity

    /**
     * Allocate a script engine session ID.
     * Called by [makeScriptSession] when a start establishes the session. A
     * session that was given an id takes it, so its script session and its
     * identity are one name.
     */
    @OptIn(ExperimentalAtomicApi::class)
    protected fun allocateScriptSession(): String {
        val sid = boundSessionIdentity() ?: "session_${scriptSessionIdCounter.incrementAndFetch()}"
        scriptSessionId = sid
        return sid
    }

    /**
     * Establish this machine's script session, the first step of every start
     * ([initialize], [start], [enterAt], and an invoked child's start), and the
     * one place a session is made (docs/adr/0096). `null` when it is
     * established; why it could not be otherwise, with what the steps made
     * released, and the start is then refused with nothing entered.
     *
     * Generated code overrides it for a machine whose document needs a
     * datamodel, through [makeScriptSession]; the default is a machine with no
     * script engine, which has no session to fail.
     */
    protected open fun establishScriptSession(): ScriptSessionFailure? = null

    /**
     * §scxml-5.3: declare this document's datamodel now, in the session the
     * start established: the document's `<data>`, each taking in place of its
     * own the value the invoke that started this session handed it under its id
     * ([declareHandedValue]), then the early-bound `<data>` of its states,
     * which never take one, then its top-level `<script>`, in that order, the
     * order Appendix D's `interpret` gives. Run by every start ([initialize],
     * [start], [enterAt]) after [establishScriptSession] answered `null` and
     * before any state is entered: a `cond` or an `assign` evaluated after it would otherwise
     * reference variables that were never declared, and a host restoring saved
     * values wants somewhere to put them. A `<data>` or a `<script>` that fails
     * raises `error.execution` as executable content does.
     *
     * Generated code overrides this for a machine that has one; the default is
     * a machine with no `<datamodel>` to declare.
     */
    protected open fun declareDatamodel() {}

    /**
     * The three steps of establishing a script session in [engine]: create it,
     * which loads the engine's shared library into it, then bind the system
     * variables, `_name` read as [sessionName] (docs/adr/0096). A step that
     * fails releases what the steps before it made, the session id included,
     * and is the answer, which names the step; the session is then not marked
     * established, so a later start asks for it again rather than running over
     * a session that is not there. `null` when every step succeeded, and the
     * session is established ([scriptEngineInitialized]).
     *
     * The body of a generated [establishScriptSession].
     */
    protected fun makeScriptSession(engine: ScxmlScriptEngine, sessionName: String): ScriptSessionFailure? {
        val sid = allocateScriptSession()
        try {
            engine.createSession(sid)
        } catch (failure: Exception) {
            // The engine keeps no session for a creation that failed.
            scriptSessionId = null
            return ScriptSessionFailure.ofCreation(failure)
        }
        try {
            // The `_ioprocessors` entries come from the same helper every other
            // backend uses ([IoProcessors.build]), so a machine reads the same
            // entry names and the same addresses whichever one runs it.
            engine.setupSystemVariables(sid, sessionName, IoProcessors.build(sid, basicHttpAccessUri))
        } catch (failure: Exception) {
            engine.destroySession(sid)
            scriptSessionId = null
            return ScriptSessionFailure.ofSystemVariables(failure)
        }
        scriptEngineInitialized = true
        return null
    }

    /**
     * Hold that the script session this machine's executable content runs in
     * was established by its start ([establishScriptSession]). A start whose
     * session could not be established was refused before anything could reach
     * here, so reaching here without one is a defect of the generated code or
     * a host that drives a machine whose start it was refused, not a condition
     * of the run (docs/adr/0096).
     *
     * @throws IllegalStateException when no session is established.
     */
    protected fun assertScriptSession() {
        check(scriptEngineInitialized) {
            "the script session is established by the start, before any executable content runs " +
                "(codegen invariant; a start that was refused leaves the machine unstarted)"
        }
    }

    /**
     * The first step of every start: release a session an earlier run left
     * (a run ended or stopped keeps its datamodel readable until then), then
     * establish this run's ([establishScriptSession]). `null` when the start
     * may go on; the failure that refuses it otherwise, with nothing of the
     * run begun.
     */
    private fun establishScriptSessionForStart(): ScriptSessionFailure? {
        releaseScriptSession()
        return establishScriptSession()
    }

    /** Destroy the established script session, if there is one, and forget its id. */
    private fun releaseScriptSession() {
        if (!scriptEngineInitialized) return
        scriptSessionId?.let { scriptEngine?.destroySession(it) }
        scriptEngineInitialized = false
        scriptSessionId = null
    }

    /**
     * docs/adr/0045: how many times each `<invoke>` of this session has
     * started, by the id the document gives it. Each start's generated id is
     * numbered by it.
     */
    private val invokeStarts = HashMap<String, Long>()

    /**
     * Count one more start of the `<invoke>` [invokeId] and answer its number,
     * counted from 1: the platform part of the id the start is made under,
     * `<state>.<start>.<invoke>` (W3C test 224 reads the state's id and a dot
     * in front of it).
     */
    protected fun nextInvokeStart(invokeId: String): Long {
        val next = (invokeStarts[invokeId] ?: 0L) + 1
        invokeStarts[invokeId] = next
        return next
    }

    // --- Active State Configuration (§scxml-5.9.2) ---

    /**
     * The active configuration: every state this machine is in, including each
     * region of an active `<parallel>`.
     *
     * Owned here and written in exactly two places — the microstep adds a
     * state as it enters it and removes one as it exits it ([run]) — plus
     * [enterAt], which replaces it whole. Generated code never touches it:
     * when it did, each machine carried its own copy of the bookkeeping, and
     * entry guarded against entering a state twice because nothing computed
     * the entry set once.
     *
     * Thread safety: Only accessed from the microstep coroutine
     * ([Dispatchers.Default] single-writer). Do not access from external threads.
     */
    private val configuration: MutableSet<S> = LinkedHashSet()

    /**
     * §scxml-3.10: what each `<history>` recorded when its parent was last
     * exited — its parent's active children for a shallow history, the active
     * atomic states below the parent for a deep one. A history absent from the
     * map has never recorded, which is what sends an entry to its default.
     */
    private val historyValues: MutableMap<HistoryId, List<S>> = mutableMapOf()

    /**
     * §scxml-5.9.2: Check if a state is in the active configuration.
     *
     * Used by generated code for In() predicate evaluation.
     * Must only be called from within the microstep loop (same coroutine as
     * [firstEnabledTransition], [onEntry], [onExit]).
     *
     * @param stateId The SCXML state ID to check
     * @return true if the state is currently active
     */
    protected fun isStateActive(stateId: String): Boolean =
        resolveState(stateId)?.let { it in configuration } ?: false

    /**
     * Appendix D's isInFinalState of [state] against the configuration as it
     * stands: a compound state whose `<final>` child is active, or a
     * `<parallel>` whose every region is in a final state, asked recursively.
     *
     * Called by generated code entering a `<final>`, which is the moment
     * §scxml-3.7 asks whether its grandparent `<parallel>` has just completed.
     */
    protected fun isStateInFinalState(state: S): Boolean = Microstep.isInFinalState(run, state, configuration)

    /**
     * §scxml-3.3: every state this machine is currently in.
     *
     * The host-facing half of [configuration], which is private because the
     * microstep loop is its only writer. A host that means to persist where a
     * machine was has to be able to READ where it is, and until this existed it
     * could not: [currentState] answers one leaf, and one leaf is not a
     * configuration of a document with `<parallel>` regions.
     *
     * Pair it with [enterAt], which takes exactly this and a current state
     * back. Journal it through [nameOfState] — the objects here are a build
     * artefact of one process, and the process that resumes is a different one.
     */
    val activeConfiguration: Set<S>
        get() = configuration.toSet()

    /**
     * §scxml-3.3: the document's own name for [state] — what a host writes down.
     *
     * The host-facing half of [stateIdOf], which generated code overrides and
     * which is `protected`.
     */
    fun nameOfState(state: S): String = stateIdOf(state)

    /**
     * §scxml-3.3: the state [name] names, or `null` when this document declares
     * no such state.
     *
     * The host-facing half of [resolveState], and the read side of the pair
     * [nameOfState] writes. Together they are what lets a journal survive its
     * own record: a host records names, and this turns them back into the
     * arguments [enterAt] asks for.
     *
     * `null` rather than a guess. A name guessed at is how a restore reaches a
     * configuration nobody recorded, and the refusal is what makes a typo in a
     * journal a reported failure instead of a machine quietly somewhere else.
     */
    fun stateOfName(name: String): S? = resolveState(name)

    /**
     * W3C SCXML Appendix D: a macrostep has completed and the configuration is
     * stable — the one moment a host may observe this machine.
     *
     * ## The contract
     *
     * Called at every macrostep boundary, at the Appendix D point: the inner
     * loop is drained (no eventless transition is enabled and the internal
     * queue is empty), the invokes of the states it entered have started, and
     * invoking raised nothing that re-opens the loop — right before the loop
     * would take the next external event. The first macrostep, the one
     * [initialize] / [start] settle, ends at the same point. An entry into the
     * loop that takes no microstep (a [tick] with nothing due) reaches the same
     * point again and calls this with the configuration unchanged; a publisher
     * that conflates equal values, as a `StateFlow` does, sees nothing new.
     *
     * A macrostep that reaches a top-level `<final>` ends the machine, and the
     * interpreter's exit then empties the configuration. It is called at the
     * moment the final state is reached, before that exit, so the host sees the
     * state the machine ended in — and not again afterwards.
     *
     * Never between microsteps. The configuration and the datamodel are only
     * consistent at a macrostep boundary; a host shown the state between two
     * microsteps would render a configuration the machine never rests in.
     *
     * `truncated` is `true` when the macrostep was stopped at the microstep
     * ceiling ([macrostepTruncated]): the configuration is then not a stable
     * one, but the loop still moves on to the external queue, so the call is
     * made rather than skipped — a host that stopped hearing would hold a stale
     * view of a machine that is still running — and the flag says what it is.
     *
     * Overridden by a generated `datamodel="sce-static"` machine to publish its
     * snapshot (SCE Accepted Subset §2.15). ⚠ Any rewrite of the event loop must
     * keep calling this at the same point.
     */
    protected open fun onMacrostepComplete(truncated: Boolean) {}

    /**
     * [onMacrostepComplete] at the point the loop has just reached — unless
     * the machine has ended, whose last boundary [flushPendingFinalState]
     * already published before the exit emptied the configuration.
     */
    private fun macrostepSettled() {
        if (isInFinalState) return
        onMacrostepComplete(macrostepTruncated)
    }

    // --- Observable State ---

    private val _currentState: MutableStateFlow<S> by lazy {
        MutableStateFlow(initialState)
    }

    /**
     * Latest state of the state machine (conflated).
     *
     * Compose integration: `val state by sm.currentState.collectAsState()`
     */
    val currentState: StateFlow<S> get() = _currentState.asStateFlow()

    private val _transitions = MutableSharedFlow<TransitionRecord<S, E>>(
        extraBufferCapacity = Channel.UNLIMITED
    )

    /**
     * All transition records (non-conflated) for debugging and logging.
     *
     * Every transition is emitted, even rapid sequential ones.
     */
    val transitions: SharedFlow<TransitionRecord<S, E>> get() = _transitions.asSharedFlow()

    /**
     * Told each transition this engine takes, by the row of its emitted
     * transition table; `null` tells nothing (docs/adr/0089).
     *
     * Unlike [transitions], which is collected later and records only a
     * targeted transition an event took, this is called synchronously, after
     * the selection and before the microstep's first exit, for every transition
     * of the optimal enabled set once and in selection order: eventless and
     * targetless ones included. A run's set of pairs is the set of rows it took,
     * the table's coverage measured on the engine that ran. It reads and is asked
     * nothing, so a machine with one set takes the same transitions as one
     * without. It runs on the thread that drives the engine, inside the
     * macrostep, and must not call back into the engine; an exception it throws
     * is not caught. Set it before `initialize` to be told the transitions the
     * first macrostep takes.
     */
    var transitionObserver: ((TransitionTaken<S>) -> Unit)? = null

    /**
     * Told each step of Appendix D this engine takes, as the run trace format
     * says it; `null` tells nothing (docs/adr/0115, D4 and D8).
     *
     * A step is the entry into the initial configuration, each microstep on
     * eventless transitions, each event taken off the internal or the external
     * queue with the microstep it selects (none when it selects nothing), or the
     * exit of the interpreter, each with the transitions it took by their rows
     * of the emitted transition table, the states it exited and entered in the
     * order it exited and entered them, and the configuration it left
     * ([TraceStep]). Each is told once it is over. [RunTrace] keeps what it is
     * told and writes the file `sce-codegen formal traces` judges against the
     * document's model.
     *
     * It reads and is asked nothing, so a machine with one set takes the steps
     * one without takes, and with none set each place a step is told asks one
     * `null` check. It runs on the thread that drives the engine, inside the
     * macrostep, and must not call back into the engine; an exception it throws
     * is not caught. Set it before `initialize` to be told the start. Setting it
     * drops a step half told to the port it replaces.
     *
     * Each step also says the data the model holds (docs/adr/0156, D17): the
     * variables it left ([traceDatamodel]), the data of the event it took
     * ([tracesEventData]), and the calls of the host it made, which the machine
     * tells from the moment a port is set as it hands each to its host
     * ([tellTraceCalls]); clearing the port gives the machine its host back.
     */
    var tracePort: ((TraceStep) -> Unit)?
        get() = trace.port
        set(value) {
            trace.set(value)
            tellTraceCalls(if (value == null) null else trace::called)
        }

    /**
     * Whether a run trace says the data of [event]: an event whose data the
     * document's model gives a type (an event of a `sce-static` document whose
     * schema declares fields). The trace port says the data its delivery carried
     * of such an event, and `null` of every other (docs/adr/0156, D17). `false`
     * by default, a machine none of whose events the model gives data.
     */
    protected open fun tracesEventData(event: E): Boolean = false

    /**
     * The machine's variables as a run trace says them once a step is over: the
     * JSON object of each `<data>` by its id with its value in the form a saved
     * state writes it, for a machine whose state a saved state holds
     * (docs/adr/0156, D17). Asked once each step is over, of a machine whose
     * trace port is set. `null` by default, a machine that writes no saved form
     * of its variables.
     */
    protected open fun traceDatamodel(): String? = null

    /**
     * From now on, tell [tell] each act the machine hands its host, by the act's
     * name with the JSON object of its arguments in the saved form, or `null`
     * for an act of no argument; `null` tells none, and the host is called as it
     * was (docs/adr/0156, D17). Asked as [tracePort] is set and cleared. Nothing
     * by default, a machine with no host.
     */
    protected open fun tellTraceCalls(tell: ((String, String?) -> Unit)?) {}

    /** What [tracePort] set, and the step being told. */
    private val trace = TraceRecorder()

    /**
     * Told each event the owner puts on the external queue and the close of the
     * inbox, each as two calls around it ([InboxPort]); `null` tells nothing
     * (docs/adr/0147, D3). A test that writes a run of the inbox as an inbox
     * history sets one before the run and reads its clock in each call.
     *
     * It reads and is asked nothing, so an engine with one set does what one
     * without does, and with none set each place it is told asks one `null`
     * check. It runs on the thread that drives the engine and must not call back
     * into the engine; an exception it throws is not caught. Set it on the
     * owner, or before the run starts.
     */
    var inboxPort: InboxPort<E>? = null

    // --- Event Queue ---

    // --- Event Metadata (§scxml-5.10) ---

    /** Internal wrapper pairing an event with its §scxml-5.10 metadata. */
    private data class QueuedEvent<E>(val event: E, val metadata: EventMetadata = EventMetadata.EMPTY)

    /**
     * §scxml-5.10: Metadata for the event currently being processed.
     * Set before the event's transitions are selected so that the generated
     * [bindCurrentEvent] can read it.
     */
    protected var currentEventMetadata: EventMetadata = EventMetadata.EMPTY

    /**
     * NL→IR Item C1 Path A (EventSchema MCU native lowering): bind the dequeued
     * event's typed `_event.data` view into the typed policy field(s) the
     * generated native guards read. Called at every point that assigns
     * [currentEventMetadata], so a stale payload from a prior event is always
     * cleared before the next microstep — an event with no typed view resets
     * the generated fields to `null`, making every typed guard fail. The base
     * implementation is a no-op; only a generated machine that lowered at least
     * one typed guard overrides it. The Kotlin twin of the Go policy's
     * `PopulateEventMetadata` + `LiftTypedPayload` / the C11 pop loop's
     * `sm->pending_payload = evt.payload`.
     *
     * The view has two sources. The type-erased carrier
     * [EventMetadata.typedPayload] is filled by ONE producer, the generated
     * `raise<Event>` inject seam; every other producer fills
     * [EventMetadata.data], so the fields are lifted out of that instead when
     * no carrier arrived. That is what lets the same guard answer the same way
     * whichever producer sent the event, including one on the far side of an
     * invoke boundary.
     *
     * An override throws [EventPayload.Refusal] when the data cannot be read as
     * the event's schema; [bindTypedPayload] refuses the delivery whole on it.
     */
    protected open fun populateTypedPayload(event: E, metadata: EventMetadata) {}

    /**
     * The door of an event just taken off a queue (docs/adr/0086, section 4.2):
     * bind it as `_event` with its typed `_event.data` view (NL→IR Item C1 Path
     * A), and answer the event the loop offers to the configuration: [queued]
     * itself, the `error.execution` that carries the refusal of a delivery whose
     * data does not fit its type, taken in its place, or `null` when such a
     * delivery is refused in a document that declares no `error.execution`.
     *
     * A refused delivery is never offered to the configuration. The verdict
     * lives here rather than in each generated machine so every one of them
     * answers alike.
     */
    private fun bindTypedPayload(queued: QueuedEvent<E>): QueuedEvent<E>? {
        currentEventMetadata = queued.metadata
        try {
            populateTypedPayload(queued.event, queued.metadata)
            return queued
        } catch (refusal: EventPayload.Refusal) {
            // §scxml-3.12.2 leaves a document that declares no `error.execution`
            // transition nothing to answer with: the delivery is refused all the
            // same, and nothing is taken in its place.
            val errorEvent = resolveEventByName("error.execution") ?: return null
            val name = eventNameOf(queued.event) ?: "the event"
            val replacement = QueuedEvent(
                errorEvent,
                EventMetadata(
                    data = errorData(ErrorReason.PAYLOAD_REFUSED, "`$name` payload: ${refusal.message}"),
                    type = "platform"
                )
            )
            // The replacement carries no typed payload, so binding it clears the
            // view the refused delivery left half read.
            currentEventMetadata = replacement.metadata
            populateTypedPayload(replacement.event, replacement.metadata)
            return replacement
        }
    }

    // --- The inbox and the owner (ARCHITECTURE.md "Engine Threading") ---

    /**
     * The inbox (docs/adr/0084): what other threads post, in the order it was
     * taken. Unbounded, so a post never blocks and is refused only once the
     * channel is closed ([closeInbox]). In the coroutine mode the loop suspends
     * on it, which is how a post wakes the loop; in the synchronous mode the
     * owner takes what it holds at each macrostep boundary. Either way what is
     * taken is applied by [drainInbox] before the external queue is consulted,
     * and before the owner puts an event of its own on that queue
     * ([enqueueExternal]); what it still holds when it closes is applied then
     * ([closeInbox]).
     *
     * Replaced only when a closed one is opened again ([openInbox]), so what is
     * posted before a run starts is kept for that run. Volatile because the
     * posting threads read the field.
     */
    @Volatile
    private var eventChannel = Channel<InboxInput<E>>(Channel.UNLIMITED)

    /** Whether [eventChannel] was closed, by [stop] or by the run reaching a top-level `<final>`. */
    @Volatile
    private var inboxClosed = false

    /**
     * The session tree this engine is a session of (ARCHITECTURE.md "Engine
     * Threading", item 3): its own until a parent starts or resumes it, and from
     * then on the parent's, handed on in [wireChild] as the tree's invokers are.
     * Volatile because the posting threads read the field.
     */
    @Volatile
    private var tree = SessionTree(this)

    /**
     * This engine's inbox: the handle a thread that does not own the engine
     * posts external events, host-run invocations' endings and Mesh deliveries
     * through. Thread-safe; everything else of the engine that changes its state
     * is an owner-thread operation (ARCHITECTURE.md "Engine Threading"). An input
     * that names a session is posted to the inbox of the session of this tree it
     * names ([postToInbox]), and a waker installed here is the tree's.
     */
    val inbox: EngineInbox<E> = object : EngineInbox<E> {
        override fun post(input: InboxInput<E>): Boolean = postToInbox(input)

        override fun wakeWith(waker: (() -> Unit)?) {
            tree.waker = waker
        }
    }

    /** Who owns this engine now: nobody, its own coroutine loop, or one thread. */
    private sealed interface Confinement {
        /** Not running: never started, or stopped. */
        data object Unowned : Confinement

        /** The coroutine mode: the loop, which holds [macrostepLock] whenever it touches the engine. */
        data object OwnLoop : Confinement

        /** The synchronous mode: the thread that started the run. */
        class OwnerThread(val thread: Any) : Confinement
    }

    @Volatile
    private var confinement: Confinement = Confinement.Unowned

    /** Whether this session runs a loop of its own, so another session's owner reaches it only by its inbox. */
    private val runsItsOwnLoop: Boolean
        get() = confinement == Confinement.OwnLoop

    /** Make the thread calling this the owner of a run of the synchronous mode. */
    private fun ownByThisThread() {
        confinement = Confinement.OwnerThread(currentThreadIdentity())
    }

    /** Whether the caller is this engine's owner, or the engine has none. */
    private fun isOwnerHere(): Boolean = when (val confined = confinement) {
        Confinement.Unowned -> true
        Confinement.OwnLoop -> holdsMacrostepLock(macrostepLock)
        is Confinement.OwnerThread -> confined.thread === currentThreadIdentity()
    }

    /**
     * Refuse [operation], an owner-thread operation, on a thread that does not
     * own this engine.
     *
     * @throws IllegalStateException naming the inbox the caller should post to.
     */
    private fun requireOwner(operation: String) {
        check(isOwnerHere()) {
            "$operation is an owner-thread operation of this engine and was called from a thread " +
                "that does not own it (ARCHITECTURE.md \"Engine Threading\"): call it from the thread " +
                "driving the engine, or post the input from this thread through the engine's inbox " +
                "(`inbox.post`)"
        }
    }

    /**
     * Whether an external event raised by [operation] on this thread joins the
     * external queue at once (the owner raises it) or is posted to the inbox (the
     * coroutine mode off its loop, or an engine not running yet).
     *
     * @throws IllegalStateException in the synchronous mode, off the owner thread.
     */
    private fun raisesOnOwner(operation: String): Boolean = when (confinement) {
        Confinement.Unowned -> false
        Confinement.OwnLoop -> holdsMacrostepLock(macrostepLock)
        is Confinement.OwnerThread -> {
            requireOwner(operation)
            true
        }
    }

    /**
     * [EngineInbox.post]: an input that names a session goes to that session's
     * inbox, looked up now ([sessionPostedTo]), so its address is resolved when
     * it is posted and not when it is drained (docs/adr/0084, D2 as amended at
     * step 10); one naming a session the tree does not hold is refused. Any
     * other input goes to this engine's own.
     */
    private fun postToInbox(input: InboxInput<E>): Boolean = when (input) {
        is InboxInput.HostInvokeEnding -> postToSession(input, input.sessionId)
        is InboxInput.MeshDelivery -> postToSession(input, input.sessionId)
        is InboxInput.ExternalEvent, is InboxInput.ExternalEventByName -> takePost(input)
    }

    /** [input] for the session [sessionId] names: this engine's own when it names none. */
    private fun postToSession(input: InboxInput<Nothing>, sessionId: String?): Boolean {
        if (sessionId == null) return takePost(input)
        val session = sessionPostedTo(sessionId) ?: return false
        return session.takePost(input)
    }

    /**
     * The session of this tree named [id], as a posting thread finds it: a child
     * the directory holds, or the tree's root. Reads nothing an owner changes
     * without publishing it.
     */
    private fun sessionPostedTo(id: String): StateMachineEngine<*, *>? {
        val held = tree
        held.childNamed(id)?.let { return it }
        val root = held.root
        return if (root.identityAsPostedTo() == id) root else null
    }

    /** Take [input] into this session's own inbox unless it is closed, and wake the tree's owner. */
    private fun takePost(input: InboxInput<E>): Boolean {
        if (!eventChannel.trySend(input).isSuccess) return false
        tree.waker?.invoke()
        return true
    }

    /** Open the inbox for a run that is starting, if the last run closed it. */
    private fun openInbox() {
        if (!inboxClosed) return
        eventChannel = Channel(Channel.UNLIMITED)
        inboxClosed = false
    }

    /**
     * Close the inbox and apply what it still holds (ARCHITECTURE.md "Engine
     * Threading"). A run that ended, or was stopped, takes no more posts; what
     * was posted before is applied as a direct call on the owner would be now:
     * an event joins the external queue of a machine that will not dequeue it
     * and is counted ([unseenExternalEvents]), and an ending finds its
     * invocation over. A closed channel still yields what it holds to
     * [drainInbox], so nothing taken is dropped unsaid.
     *
     * A child session then leaves the tree's directory, so a post naming it is
     * refused from here and never while its inbox is open (docs/adr/0084, D2 as
     * amended at step 10). The one place it leaves, whichever way it ended: its
     * top-level `<final>`, its stop by the parent's cancel or the parent's own
     * stop, or its release by the parent's [cleanup]. Each is made by the
     * child's owner: the tree's owner, or in the coroutine mode the child's own
     * loop, or a thread holding its macrostep lock.
     */
    private fun closeInbox() {
        // Told only when the inbox was open: a run that ended at a top-level
        // `<final>` and is then stopped closes it once.
        val port = inboxPort.takeUnless { inboxClosed }
        port?.closeBegins()
        eventChannel.close()
        inboxClosed = true
        port?.closeEnds()
        drainInbox()
        assignedSessionId?.let { tree.leave(it, this) }
    }

    /** A [drainInbox] is applying what the inbox held; the owner's only. */
    private var drainingInbox = false

    /**
     * The owner's half of the inbox (docs/adr/0084): apply, on the owner,
     * everything posted so far, in the order it was taken, each by the
     * owner-thread operation of the same name ([applyInboxInput]). Called at
     * each macrostep boundary, before the external queue is consulted, so what
     * was posted joins it behind what the macrostep that just ended queued; and
     * by [enqueueExternal], before the owner puts an event of its own on it.
     *
     * One drain at a time. Applying an input reaches [enqueueExternal] again: a
     * posted event is raised by the owner's own body, and a posted ending raises
     * its `done.invoke`. That call must not drain in turn, or the inputs posted
     * after the one being applied would join the queue ahead of what it raises.
     * Inside a drain it is a plain push, and the drain takes the rest in order.
     *
     * [first] is an input already taken off the inbox, oldest of all: the one
     * the coroutine loop's wait received ([awaitNextExternalEvent]). It is the
     * head of the inbox, not an event of the owner's own, so it is applied as
     * the first input of this drain, under the same guard. Applied outside it,
     * the posted event it carries would reach [enqueueExternal], whose drain
     * would queue what was posted after it ahead of it.
     */
    private fun drainInbox(first: InboxInput<E>? = null) {
        if (drainingInbox) {
            // Unreachable for [first]: the loop's wait runs between macrosteps,
            // never inside a drain. Applied all the same rather than dropped.
            first?.let { applyInboxInput(it) }
            return
        }
        drainingInbox = true
        try {
            var input = first ?: eventChannel.tryReceive().getOrNull()
            while (input != null) {
                applyInboxInput(input)
                input = eventChannel.tryReceive().getOrNull()
            }
        } finally {
            drainingInbox = false
        }
    }

    /**
     * The one door onto the external queue for what the owner puts on it: a
     * `<send>` to this session, an event a host raises on the owner, a host-run
     * invocation's ending, a child's `done.invoke` or its send to `#_parent`, a
     * delayed send come due. docs/adr/0084, D2: that queue takes events in the
     * order they arrived, and what another thread posted before this call
     * arrived first (W3C test 201: the BasicHTTP listener posts `event1` while
     * the send waits for it, and the `timeout` sent next must come second), so
     * the inbox is applied before [queued] joins the queue.
     *
     * The internal queue has no such door: it is the running macrostep's own,
     * and arrival order is a property of the external queue, so a `<raise>` or
     * a platform error waits for no post ([enqueueInternal]).
     */
    private fun enqueueExternal(queued: QueuedEvent<E>) {
        // docs/adr/0147, D3: an event of the owner's own is told before the drain
        // its enqueue begins with; an input the drain applies, inside it.
        val port = inboxPort
        val posted = drainingInbox
        port?.enqueueBegins(queued.event, queued.metadata, posted)
        drainInbox()
        externalEventQueue.addLast(queued)
        port?.enqueueEnds(queued.event, queued.metadata, posted)
    }

    /**
     * Apply one posted [input] by the operation a direct call on the owner makes.
     *
     * An event is raised by that operation's body as the owner raises it, onto
     * the external queue: the drain is the owner's, so it never asks again
     * whether to post. Asking would answer "post" on an engine that has no
     * owner yet, and stopping one closes the inbox this drain is emptying.
     * Within the drain, that body's push drains nothing ([drainInbox]).
     */
    private fun applyInboxInput(input: InboxInput<E>) {
        when (input) {
            is InboxInput.ExternalEvent -> raiseExternal(input.event, input.metadata, onOwner = true)
            is InboxInput.ExternalEventByName -> raiseExternalByName(input.name, input.metadata, onOwner = true)
            is InboxInput.HostInvokeEnding -> applyHostInvokeEnding(input)
            is InboxInput.MeshDelivery -> applyMeshDelivery(input)
        }
    }

    /**
     * A posted [ending], applied by the call the host would have made on this
     * session's owner. Whatever this inbox holds is this session's: an ending
     * that named a session was posted to that session's inbox ([postToInbox]).
     */
    private fun applyHostInvokeEnding(ending: InboxInput.HostInvokeEnding) {
        if (ending.done) {
            completeHostInvoke(ending.processorType, ending.invokeId, ending.token, ending.data, ending.origin)
        } else {
            failHostInvoke(ending.processorType, ending.invokeId, ending.token, ending.data, ending.origin)
        }
    }

    /**
     * A posted Mesh [delivery], applied with [applyMeshCall] on this session,
     * which it was posted to ([postToInbox]) as [applyHostInvokeEnding]'s ending
     * was.
     */
    private fun applyMeshDelivery(delivery: InboxInput.MeshDelivery) {
        applyMeshCallWith(delivery.call, onOwner = true)
    }

    /**
     * §scxml-3.12.1: Internal events from <raise> are processed
     * before external events. This queue is drained first each microstep.
     */
    private val internalEventQueue = ArrayDeque<QueuedEvent<E>>()

    /** External event queue for sync mode (C++ externalQueue_ pattern). */
    private val externalEventQueue = ArrayDeque<QueuedEvent<E>>()

    // --- HTTP Send (§scxml-C-2: BasicHTTP Event I/O Processor) ---

    /**
     * §scxml-C-2: HTTP send request descriptor.
     *
     * Carries all data needed to build and dispatch an HTTP POST request
     * for BasicHTTPEventProcessor sends. Platform-agnostic — actual HTTP
     * dispatch is handled by the [onHttpSend] callback set by the test harness.
     */
    data class HttpSendRequest(
        val target: String,
        val eventName: String = "",
        val content: String = "",
        val params: Map<String, List<String>> = emptyMap(),
        val sendId: String = ""
    )

    /**
     * §scxml-C-2: Callback for HTTP send dispatch.
     *
     * Set by the test harness (W3CHttpTestBase) to route BasicHTTPEventProcessor
     * sends to an actual HTTP POST client. Matches C++ HttpSendHelper pattern
     * where the engine delegates HTTP dispatch to a platform-specific client.
     *
     * Returning is a delivery. Throwing [HttpSendFailure] says the request was
     * not delivered, and the engine reports the send as one it was unable to
     * dispatch ([performHttpSend]).
     *
     * Volatile for visibility across threads (async mode safety).
     */
    @Volatile
    var onHttpSend: ((HttpSendRequest) -> Unit)? = null

    /**
     * §scxml-C-2: Dispatch an HTTP POST send action.
     *
     * Called by generated code when send type is BasicHTTPEventProcessor
     * and target is an HTTP URL. Delegates to [onHttpSend] callback.
     *
     * §scxml-6.2.4: a send the processor is unable to dispatch puts
     * `error.communication`, carrying the send id, on the internal queue. That
     * is a callback that throws [HttpSendFailure], saying the request was not
     * delivered, and a machine given no callback at all, which has no way to
     * dispatch it: neither is dropped unsaid.
     *
     * @param target HTTP target URL
     * @param eventName SCXML event name (becomes _scxmleventname param)
     * @param content Content body for content-only sends
     * @param params Form parameters map (multi-value)
     * @param sendId W3C SCXML sendid for correlation
     */
    protected fun performHttpSend(
        target: String,
        eventName: String,
        content: String,
        params: Map<String, List<String>>,
        sendId: String
    ) {
        val transport = onHttpSend
        if (transport == null) {
            raiseUndeliveredHttpSend(sendId, "no BasicHTTP transport is registered (onHttpSend)")
            return
        }
        try {
            transport(HttpSendRequest(target, eventName, content, params, sendId))
        } catch (failure: HttpSendFailure) {
            raiseUndeliveredHttpSend(sendId, "the BasicHTTP request to $target was not delivered: ${failure.message}")
        }
    }

    /**
     * §scxml-6.2.4: report a BasicHTTP send this processor was unable to
     * dispatch: `error.communication` carrying the send id, on the internal
     * queue. A document that declares no `error.communication` resolves
     * nothing, and nothing is raised.
     */
    private fun raiseUndeliveredHttpSend(sendId: String, reason: String) {
        val communicationError = resolveEventByName("error.communication") ?: return
        raisePlatformError(communicationError, ErrorReason.TARGET_UNREACHABLE, reason, sendId)
    }

    /**
     * §scxml-C-2 + §scxml-6.2.4: Schedule a delayed HTTP POST send action.
     *
     * A delay is a property of the send and not of the processor it named, so a
     * delayed BasicHTTP send waits in the queue every delayed send does: one
     * deadline order, one `<cancel sendid>` path (§scxml-6.3), one answer from
     * the next-deadline query, and — in the asynchronous mode as in the
     * synchronous — a deadline that fires. Its entry is the host-served shape
     * carrying the BasicHTTP type, and the deadline performs the POST through
     * [performHttpSend] (see [performDeferredHostSend]).
     *
     * A separate list for it, drained in its own loop, was the shape this
     * replaces: its entries neither interleaved by deadline with the others nor
     * got a macrostep between them, and the asynchronous mode never drained it.
     *
     * @param delayUs Delay in microseconds before dispatching the HTTP POST
     */
    protected fun scheduleHttpSend(
        delayUs: Long,
        target: String,
        eventName: String,
        content: String,
        params: Map<String, List<String>>,
        sendId: String
    ) {
        scheduleHostSend(
            sendId,
            delayUs,
            HostSendRequest(
                processorType = IoProcessors.BASIC_HTTP_PROCESSOR,
                eventName = eventName,
                target = target,
                content = content,
                params = params,
                sendId = sendId
            )
        )
    }

    // --- Host-served Event I/O Processors (§scxml-6.2.5) ---

    /**
     * What a `<send>` addressed to a host-served processor said.
     *
     * The clause makes the Event I/O Processor identifier extensible, so the
     * set is open by design. SCE implements two of them; anything else was
     * refused with `error.execution` and no platform could widen the set — a
     * consumer could name a processor and be refused, but not name one and be
     * served. A host declares the types it serves at build time (so codegen
     * emits a dispatch instead of a refusal) and registers a handler for each
     * at run time.
     *
     * The Kotlin port of `sce_rust_runtime::HostSendRequest`, field for field,
     * for the reason [HttpSendRequest] beside it matches its siblings: one
     * host described once, ported rather than redesigned.
     *
     * Every field is what the document wrote, not an interpretation of it.
     * [processorType] is present even though the handler was looked up by it,
     * because one handler may serve several types. [target] is passed through
     * uninterpreted — the specification leaves a target's meaning to the
     * processor that serves it. [params] is a multi-map because `<param>` may
     * repeat and every value must be delivered.
     */
    data class HostSendRequest(
        val processorType: String,
        val eventName: String = "",
        val target: String = "",
        val content: String = "",
        val params: Map<String, List<String>> = emptyMap(),
        val sendId: String = "",
        /**
         * The event's data exactly as a local delivery of this send would
         * carry it in `_event.data` (§scxml-5.10): the namelist and `<param>`
         * pairs as JSON, or the `<content>`, or empty. Computed once by the
         * generated send site, so a host that forwards the event — the Mesh
         * router puts it in an envelope — forwards the engine's serialisation
         * rather than a second one made from [params] that could differ.
         */
        val eventData: String = "",
        /**
         * `_event.invokeid` of the event being processed when the `<send>`
         * executed, empty when it had none. A send made while handling an event
         * carries its invokeid back out, as a W3C child's send to its parent
         * does (§scxml-6.4.1); a Mesh router matches the reply a document sends
         * to the request it received by nothing else (SCE_MESH.md §mesh-10.7).
         * Taken when the send executes, so a delayed one carries the invokeid
         * current then, not when it fires.
         */
        val invokeId: String = "",
        /**
         * The message as the value the generated code holds, for a processor
         * whose messages are values and never encodings: the test profile's
         * test-port processor, whose send carries its specific template's
         * value, a record of the type the event schema's unit declares
         * (docs/SCE_TEST_PROFILE.md §12.3; docs/adr/0091, C2), with the name of
         * that type and the writer of its canonical form in the test log
         * (§12.5, `com.sce.runtime.test.messageValue`). Null for every other
         * send, whose data is [eventData], so a send site that names no value
         * is unchanged.
         *
         * A saved state does not carry it: a test-port send has no delay (the
         * test profile's P6), so none is pending when a machine is saved, and a
         * restored host send is one of another processor, whose value is null.
         */
        val value: com.sce.runtime.test.TestValue? = null,
    )

    /**
     * One event a host-served act produced.
     *
     * The engine raises each on the external queue, which is where a reply
     * from outside the machine belongs (§scxml-C-1). A name the generated
     * machine does not declare is dropped, matching what the engine does with
     * any such event.
     *
     * [origin] is the reply's `_event.origin` and `_event.origintype`, in the
     * host's own terms (docs/adr/0090, section 2): the host processor's type and
     * the address a `<send>` of that type reaches the party at. `null` when the
     * reply names no party, and then both fields read empty; the engine never
     * fills in the SCXML processor's type for a host.
     */
    data class HostSendResponse(
        val eventName: String,
        val eventData: String = "",
        val origin: EventOrigin? = null,
    )

    /**
     * What a host registers for one declared processor type.
     *
     * Answers with the events the act produced, IN ORDER. A list rather than a
     * single reply, for one reason: an act can produce two observations that
     * the document must see in a particular order, and every other way of
     * expressing that costs portability or hides state.
     *
     * `examples/ai_loop/` is the case. Its `priming` state leaves on
     * `prompt.sent` — "the session has been told what it is here for" — and
     * only then is the machine somewhere a turn result means anything;
     * reporting the turn first leaves the run sitting in `priming` forever.
     *
     * An empty list is "performed, nothing to report", the common case for a
     * fire-and-forget act and for real work that will answer later through the
     * host's own loop. It is NOT an error.
     */
    private val hostProcessors = mutableMapOf<String, (HostSendRequest) -> List<HostSendResponse>>()

    /**
     * §scxml-6.2.5: register what performs every `<send type="<t>">` this
     * machine executes.
     *
     * The build's half of the contract is the `--host-processor` declaration
     * that made codegen emit a dispatch here instead of a refusal. A type
     * declared to the build and never registered raises `error.execution` at
     * the send, because from the document's side an act nobody performed is
     * the same either way.
     *
     * Registering twice for one type replaces the handler: two handlers for
     * one type would make dispatch depend on registration order, and a host
     * re-registering during a run means to change what serves the act.
     *
     * @throws IllegalArgumentException when [processorType] is under
     *   [RESERVED_TYPE_PREFIX]; the Mesh router has its own door,
     *   [registerMeshRouter].
     */
    fun registerEventProcessor(
        processorType: String,
        handler: (HostSendRequest) -> List<HostSendResponse>
    ) {
        refuseReservedType("registerEventProcessor", processorType)
        hostProcessors[processorType] = handler
    }

    /**
     * Register [router] as the Event I/O Processor Mesh sends reach — the build
     * lowers a `<send target="#peer">` to `<send type="sce:mesh">` and reports
     * `needs_mesh_router` on its manifest when the machine has one.
     *
     * The one way to serve [MESH_PROCESSOR_TYPE]: [registerEventProcessor]
     * refuses the reserved prefix, so a router is only ever installed by a call
     * that names itself one. Unregistered, a Mesh send raises `error.execution`
     * as any host processor without a handler does; a registered router that
     * cannot reach the peer raises `error.communication` itself.
     */
    fun registerMeshRouter(router: (HostSendRequest) -> List<HostSendResponse>) {
        hostProcessors[MESH_PROCESSOR_TYPE] = router
    }

    /**
     * Register [router] as the invoker Mesh request/replies reach — the build
     * lowers `<invoke type="sce:mesh-rpc">` (SCE_MESH.md §mesh-9.5) to a
     * host-run invoke of [MESH_RPC_INVOKE_TYPE], with the request's event in
     * the reserved `_mesh_event` param and its deadline, when the document gave
     * one, in `_mesh_deadline_ms`.
     *
     * The invoke half of [registerMeshRouter], and for the same reason the one
     * way to serve the type: [registerInvoker] refuses the reserved prefix.
     * Unregistered, a Mesh request raises `error.execution` as any host-run
     * invoke without an invoker does; the router answers with
     * [completeHostInvoke] or [failHostInvoke], naming the peer that answered.
     */
    fun registerMeshRpcInvoker(router: (HostInvokeEvent) -> HostInvokeResponse?) {
        meshRpcInvoker = router
    }

    /**
     * The factory of the routers of this machine's children (SCE_MESH.md, Child
     * Sessions in Mesh): registered by the host on a machine it starts, and on a
     * child by the router its parent gave it, which answers for the child's
     * children.
     */
    private var childMeshRouters: ChildMeshRouters? = null

    /** The router this machine was given as a child session; `null` for one its host started. */
    private var installedMesh: ChildMeshRouter? = null

    /**
     * Register the factory of the routers of this machine's children
     * (SCE_MESH.md, Child Sessions in Mesh; docs/adr/0043).
     *
     * A child session started by `<invoke type="scxml">` is given none of this
     * machine's registrations: its peer sends would leave under this machine's
     * name. [startInvoke] asks [factory] instead, each time an invocation starts
     * a child (on entry, on a restore, and for the candidate a hybrid `<invoke>`
     * chose), with the invoke's id and the stem of the child's document, and
     * installs the answer on the child before the child initializes. A factory
     * that answers `null`, or none registered, leaves the child with no router:
     * its peer send raises `error.execution` in the child, and nothing falls back
     * to this machine's router.
     */
    fun registerChildMeshRouters(factory: ChildMeshRouters) {
        childMeshRouters = factory
        // docs/adr/0045: a child a restore resumed is owed its router, asked now
        // that there is a factory and before the host drives this machine, so the
        // router is installed before the child does anything. One that has ended
        // is not asked for, and a factory registered again asks for none twice.
        val owed = owedChildMeshes.toList()
        owedChildMeshes.clear()
        for (resumed in owed) {
            if (!resumed.child.isInFinalState) startChildMesh(resumed.child, resumed.invokeId, resumed.document)
        }
    }

    /**
     * Ask this machine's factory for the router of [child], which the invoke
     * [invokeId] is starting from the document whose stem is [document], and
     * install the answer on [child]. Leaves [child] as it is when no factory is
     * registered or it answers `null`.
     */
    private fun startChildMesh(child: StateMachineEngine<*, *>, invokeId: String, document: String) {
        val router = childMeshRouters?.invoke(invokeId, document) ?: return
        child.installChildMeshRouter(router)
    }

    /**
     * Install [router] as this machine's Mesh router, its request invoker and the
     * factory of its children's routers — the three a host installs on a machine
     * it starts, served by the one router the parent was given for this session.
     */
    private fun installChildMeshRouter(router: ChildMeshRouter) {
        registerMeshRouter { request -> router.send(request) }
        registerMeshRpcInvoker { event -> router.invoke(event) }
        childMeshRouters = { invokeId, document -> router.childRouter(invokeId, document) }
        installedMesh = router
    }

    /**
     * Apply what arrived for this machine on the router its parent gave it, in
     * the order the router released it ([applyMeshCall]). The parent calls it
     * each time it drives this child, before the child's macrostep. Does nothing
     * for a machine given no router. An owner-thread operation; a router that
     * receives on a thread of its own posts each call to the tree's [inbox] as an
     * [InboxInput.MeshDelivery] naming the session instead.
     */
    fun applyMeshCalls() {
        requireOwner("applyMeshCalls")
        val router = installedMesh ?: return
        for (call in router.takeCalls()) {
            applyMeshCall(call)
        }
    }

    /**
     * Tell this engine one thing its Mesh endpoint has for it: raise an event
     * with the `_event` the endpoint built, or end a Mesh request. An event name
     * the machine does not declare is dropped, as the engine drops any such
     * event; an end the engine no longer waits for is refused by the token
     * check. An answer carries the pair the Mesh transport writes for the peer
     * that answered (docs/adr/0090, section 2): `_event.origin` `mesh://<source>`
     * and origin type `sce:mesh-rpc` (SCE_MESH.md §mesh-9.5); a deadline the
     * requester reached itself has no peer to name, and carries none. The one body a host
     * core's top-level machine and a child session are told through. An
     * owner-thread operation, posted from another thread as an
     * [InboxInput.MeshDelivery].
     */
    fun applyMeshCall(call: MeshCall) {
        requireOwner("applyMeshCall")
        applyMeshCallWith(call, raisesOnOwner("applyMeshCall"))
    }

    /**
     * The one body of [applyMeshCall], and of a posted [InboxInput.MeshDelivery]
     * the owner applies: a raise joins the external queue when [onOwner], and
     * is posted to [inbox] otherwise, as [sendEventByName] decides.
     */
    private fun applyMeshCallWith(call: MeshCall, onOwner: Boolean) {
        when (call) {
            is MeshCall.Raise -> raiseExternalByName(call.name, call.metadata, onOwner)
            is MeshCall.EndInvoke -> {
                val origin = call.source?.let(::meshRpcReplyOrigin)
                if (call.failed) {
                    failHostInvoke(MESH_RPC_INVOKE_TYPE, call.invokeId, call.token, call.data, origin)
                } else {
                    completeHostInvoke(MESH_RPC_INVOKE_TYPE, call.invokeId, call.token, call.data, origin)
                }
            }
        }
    }

    /**
     * The child session this machine is has ended: tell the router its parent
     * gave it, once. Called after the child reached a top-level `<final>`, or
     * after it was stopped because the invoking state exited, so a send the child
     * made while stopping was handed over first.
     */
    fun detachMesh() {
        val router = installedMesh ?: return
        installedMesh = null
        router.detach()
    }

    /**
     * Whether a handler is registered for [processorType].
     *
     * Two things can go wrong with a host-served send — no handler, or a
     * handler that answered nothing — and only the first is an error. The
     * generated site reads this to tell them apart, which is why it is public.
     */
    fun hasEventProcessor(processorType: String): Boolean =
        hostProcessors.containsKey(processorType)

    // ── §scxml-6.4.1: `<invoke>` the HOST runs ────────────────────────────
    //
    // The clause leaves the invokable set to the platform in the same words
    // §scxml-6.2.5 uses for `<send>`, so a host may implement its own `type`
    // here too — but an invoke is not a send. It has a LIFETIME: it starts
    // when the state is entered, it is cancelled if the state exits, and the
    // document may be waiting on `done.invoke.<id>`. That is why the handler
    // receives an event rather than a bare request, and why this is a second
    // registry rather than a second use of the first: a host that can deliver
    // an event is not thereby able to run a process it must also be able to
    // stop.

    /** An `<invoke>` the host runs, at the point the state was entered. */
    data class HostInvokeRequest(
        val processorType: String,
        /**
         * The invoke's id, auto-derived when the author declared none. This is
         * the name the DOCUMENT waits on: a completion is
         * `done.invoke.<invokeId>`, so a host that finishes asynchronously
         * must keep it.
         */
        val invokeId: String = "",
        /** `<invoke src="...">`, empty when the document named none. */
        val src: String = "",
        /** `<param>` values keyed by name; repeats keep document order. */
        val params: Map<String, List<String>> = emptyMap(),
        /**
         * The namelist and `<param>` pairs as JSON, typed as the data model
         * holds them — the text a local `<send>` with the same pairs would
         * carry in `_event.data` (§scxml-5.10) — or empty when there are none.
         * Params the build marked as envelope metadata (SCE_MESH.md
         * §mesh-9.5's `_mesh_*`) are left out. Computed once by the generated
         * invoke site, so a host that forwards the request — the Mesh router
         * puts it in an envelope — forwards the engine's serialisation rather
         * than a second one made from [params], which are text and have lost
         * their types.
         */
        val eventData: String = "",
        /** Inline `<content>`, empty when the document carried none. */
        val content: String = "",
        /**
         * Which start of this invoke this is. The engine assigns it, and a
         * host that finishes later hands it back to [completeHostInvoke].
         *
         * The id alone cannot say it: a state that exits and is entered again
         * starts the same `<invoke>` a second time under the same id, and a
         * result the first run produces after it was cancelled would otherwise
         * read as the second run's (§scxml-6.4 — once the state has exited,
         * what the cancelled process sends is ignored). Distinct for every
         * start of every invocation within one engine.
         */
        val token: Long = 0,
        /**
         * Whether this start resumes an invocation a saved machine was running
         * (SCE Accepted Subset §2.15, "Saving and restoring") and not one the
         * document just began.
         *
         * The process that ran it is gone with the process that saved it, so the
         * engine starts it again from the request it saved: the same id, the same
         * parameters, a new [token], and the deadline it had left. A host with no
         * memory of the invocation takes it as any other start, which is the right
         * reading; one that kept its own record of the work under the id may pick
         * it up instead of beginning again. Always `false` for an invocation the
         * document starts.
         */
        val restarted: Boolean = false,
        /**
         * The id of the session that started the invocation (docs/adr/0045): the
         * machine's own for one of its `<invoke>`s, a child's for one the child
         * made. The engine assigns it. A host that serves a type to part of the
         * tree refuses the other sessions' requests with the response's refusal,
         * and ends an invocation of any session through the machine it holds, by
         * this id and the request's [token] ([completeHostInvokeIn]).
         */
        val sessionId: String = "",
        /**
         * Which start of this `<invoke>` in its session this is, counted from 1
         * (docs/SCE_HOST_FEATURES.md, section 1, "Identity"). The engine assigns
         * it, and a saved state carries it with the invocation and the count of
         * each `<invoke>`'s starts.
         *
         * With [sessionId] and [invokeId] it names the invocation across a save
         * and a restore, which [token] does not: a restore starts a running
         * invocation again under the number it had, so a host that kept what it
         * answered under that identity answers the repeat with it
         * (docs/adr/0107, D4). A start the document makes after the earlier one
         * ended takes the next number.
         */
        val start: Long = 0,
        /**
         * The incarnation of the root of the session that started it
         * (docs/adr/0150, D6), the fourth member of its identity: a session made
         * again under the id an earlier one had draws another, so a host keys
         * nothing of an earlier life under this one. The engine assigns it;
         * `null` for a session restored from a state saved before format 5,
         * which keeps the identity it was started under.
         */
        val incarnation: Incarnation? = null,
    )

    /**
     * An `<invoke>` the host was running, at the point its state exited.
     * [token] is the one its start carried, so a host running more than one
     * start of the same id stops the right one.
     */
    data class HostInvokeCancel(val processorType: String, val invokeId: String, val token: Long = 0)

    /**
     * One turn of a host-run invoke's lifecycle. Exactly one arm is non-null.
     *
     * Both go to ONE registered handler rather than to two separately
     * registered callbacks, because a host that can start an invocation and
     * cannot stop it is not a working invoker — and two registrations make
     * that state reachable.
     */
    data class HostInvokeEvent(
        val start: HostInvokeRequest? = null,
        val cancel: HostInvokeCancel? = null
    )

    /**
     * A host invoker's answer to a start; an answer to a cancel is ignored.
     *
     * [doneData] null is the ordinary case: the work outlives the call and the
     * host reports it through [completeHostInvoke] with the request's token
     * when it finishes. SCE does not synthesise a completion the host did not
     * report — an invoked process that never terminates never fires
     * `done.invoke`, which is what §scxml-6.4 says.
     *
     * [refusal] says the host could not start the invocation at all: it is
     * `_event.data` for the `error.execution` the engine raises instead (W3C
     * SCXML 6.4.1 — an invocation that cannot be started is an error of the
     * element, not an `error.invoke` of a process that ran). Text, or JSON when
     * the host reports a structured reason, as a Mesh router does with
     * SCE_MESH.md §mesh-10.7.1's `{"reason":"invokeSrcNotFound", …}`. A
     * refused invocation never started: its deadline is dropped, no cancel
     * follows, and a completion reported for it later is refused. It overrides
     * [doneData], since nothing ran to complete.
     */
    data class HostInvokeResponse(val doneData: String? = null, val refusal: String? = null)

    /**
     * The invokers a host registered, by type, which serve every session of this
     * machine's tree: a parent hands this very map to each child it starts or
     * resumes, so a registration made later serves the children already running
     * (docs/adr/0045, section 3). The set of invocable types is the processor's
     * (§scxml-6.4.1), not a session's, and an invoker carries no identity.
     */
    private var sharedHostInvokers = mutableMapOf<String, (HostInvokeEvent) -> HostInvokeResponse?>()

    /**
     * The invoker Mesh requests reach ([registerMeshRpcInvoker]), this session's
     * own and never shared: a child's is its router's, and a parent's would send
     * under the parent's name.
     */
    private var meshRpcInvoker: ((HostInvokeEvent) -> HostInvokeResponse?)? = null

    /** The invoker serving [processorType] in this session, or `null` when none does. */
    private fun hostInvokerFor(processorType: String): ((HostInvokeEvent) -> HostInvokeResponse?)? =
        if (processorType == MESH_RPC_INVOKE_TYPE) meshRpcInvoker else sharedHostInvokers[processorType]

    /**
     * Every host-run invocation started and neither completed nor cancelled,
     * mapped to its start's token. One entry per key: an `<invoke>` belongs
     * to one state and a state is in the configuration at most once, so the
     * same id is never running twice; a restart replaces the entry, and its
     * new token is what makes the first run's reply stale.
     *
     * The request each start was made with is kept beside its token: a saved
     * machine writes it down, and a restore starts the invocation again from it
     * rather than evaluating the element a second time.
     */
    private val startedHostInvokes = mutableMapOf<Pair<String, String>, StartedHostInvoke>()

    /** A host-run invocation that was started and has neither completed nor been cancelled. */
    private class StartedHostInvoke(val token: Long, val request: HostInvokeRequest)

    /**
     * What a restored host-run invocation has left of its deadline (SCE Accepted
     * Subset §2.15).
     */
    private sealed interface RestoredDeadline {
        /** The invocation had none. */
        data object None : RestoredDeadline

        /** It comes due at [atUs], microseconds of this engine's own clock. */
        data class At(val atUs: Long) : RestoredDeadline

        /** It came due while the machine was away. */
        data object Passed : RestoredDeadline
    }

    /**
     * A host-run invocation a saved state listed, waiting for the first
     * macrostep the host drives to start it again.
     */
    private class RestoredHostInvoke(val request: HostInvokeRequest, val deadline: RestoredDeadline)

    /**
     * The host-run invocations a restore re-armed and the engine has not yet
     * started again, in the order a saved state listed them.
     *
     * Not started by the restore itself: a host may register its invokers after
     * restoring, and a Rust host must (it registers them on the engine the
     * restore returns), so both backends start them where an invocation the
     * document entered would start — at the top of the first macrostep the host
     * drives, ahead of the events the saved machine had queued.
     */
    private val restoredHostInvokes = mutableListOf<RestoredHostInvoke>()

    /** The token the next host-run start receives. */
    private var nextHostInvokeToken: Long = 0

    /**
     * How many times each host-run `<invoke>` has started in this session, by
     * its id: what numbers a start ([HostInvokeRequest.start]; docs/adr/0107,
     * D4). A save writes it and a restore carries it on.
     */
    private val hostInvokeStarts = mutableMapOf<String, Long>()

    /**
     * How many ids this machine has generated for a `<send idlocation>`: the
     * number the last one carried. Counted per machine, not per process, so a
     * machine's ids do not depend on what else ran beside it, and carried
     * through a saved state, so a restored machine never hands the document an
     * id an earlier run already did — the document may still hold it.
     */
    private var autoSendSeq: Long = 0

    /**
     * The id for a `<send idlocation>`, which the document keeps and may name in
     * a `<cancel>` later: `_auto_send_` and the number of ids this machine has
     * generated, counted from one. Unique within the machine, as the send's id
     * must be, and the same text on every backend.
     */
    protected fun nextAutoSendId(): String = "_auto_send_${++autoSendSeq}"

    /**
     * How many host-run invocations' `done.invoke` events the engine refused
     * because they did not arrive through [completeHostInvoke].
     *
     * A refusal is correct — such an event may be a cancelled run's late
     * reply — and saying it happened is not optional: a host that raised its
     * completion the old way and saw the document never move would otherwise
     * have nothing to find.
     */
    var refusedHostInvokeCompletions: Long = 0
        private set

    /**
     * §scxml-6.4.1: the ids of the `<invoke>`s this document hands to a host
     * invoker. Their `done.invoke.<id>` is accepted only through
     * [completeHostInvoke]. Empty — nothing refused — unless the generated
     * machine was built with a host-invoker declaration.
     */
    protected open val hostInvokeIds: Set<String> = emptySet()

    /**
     * §scxml-6.4: whether [queued] is a host-run invocation's `done.invoke`
     * that did not come through [completeHostInvoke] — refused at dequeue,
     * because it may be a cancelled run's late reply. Counts the refusal.
     */
    private fun refusesHostInvokeCompletion(queued: QueuedEvent<E>): Boolean {
        if (queued.metadata.hostInvokeToken != null || hostInvokeIds.isEmpty()) return false
        val name = eventNameOf(queued.event) ?: return false
        val isHostCompletion = if (name.startsWith(DONE_INVOKE_PREFIX)) {
            name.removePrefix(DONE_INVOKE_PREFIX) in hostInvokeIds
        } else {
            // The generic `done.invoke` a document that names no specific
            // completion receives: its invokeid says whose completion it is.
            name == DONE_INVOKE_EVENT && queued.metadata.invokeId in hostInvokeIds
        }
        if (!isHostCompletion) return false
        refusedHostInvokeCompletions++
        return true
    }

    /**
     * §scxml-6.4.1: register what RUNS every `<invoke type="<t>">` this
     * machine executes.
     *
     * Separate from [registerEventProcessor] because they are separate
     * contracts. Registering twice for one type replaces the handler.
     *
     * @throws IllegalArgumentException when [processorType] is under
     *   [RESERVED_TYPE_PREFIX], for the reason [registerEventProcessor] gives.
     */
    fun registerInvoker(
        processorType: String,
        handler: (HostInvokeEvent) -> HostInvokeResponse?
    ) {
        refuseReservedType("registerInvoker", processorType)
        sharedHostInvokers[processorType] = handler
    }

    /** Whether an invoker is registered for [processorType]. */
    fun hasInvoker(processorType: String): Boolean = hostInvokerFor(processorType) != null

    /**
     * §scxml-6.4.1: start a host-run invocation, reporting whether anything
     * ran.
     *
     * `false` means no invoker was registered, which the generated site turns
     * into `error.execution` — an invoke nobody ran is the same fact whether
     * the type was undeclared or the handler was never wired up.
     *
     * A started invocation is RECORDED here: "is this one still running?" is
     * the question both the cancel path and a completion have to answer, and
     * answering it in each backend's template would be the same bookkeeping
     * written once per language. The token is assigned and recorded BEFORE
     * the handler runs, so a handler that completes synchronously completes an
     * invocation the engine already knows is running.
     */
    protected fun performHostInvoke(request: HostInvokeRequest): Boolean {
        if (hostInvokerFor(request.processorType) == null) return false
        // A [HOST_INVOKE_DEADLINE_PARAM] is the engine's, not the host's: it is
        // taken out of the request and armed with the start. A value that is not
        // a whole number of milliseconds raises `error.execution` and starts
        // nothing — an argument of the element that cannot be evaluated
        // (§scxml-6.4.1) — and the call answers `true` because the report has
        // been made; `false` is kept for "no invoker ran it", asked first above
        // because it is the prior fact.
        val deadlineValues = request.params[HOST_INVOKE_DEADLINE_PARAM]
        val deadlineMs = deadlineValues?.singleOrNull()?.let(::parseHostInvokeDeadlineMs)
        if (deadlineValues != null && deadlineMs == null) {
            resolveEventByName("error.execution")?.let {
                raisePlatformError(
                    it,
                    ErrorReason.PARAM_UNFIT,
                    "<invoke type='${request.processorType}' id='${request.invokeId}'>: " +
                        "$HOST_INVOKE_DEADLINE_PARAM='${deadlineValues.joinToString(",")}' " +
                        "is not a whole number of milliseconds"
                )
            }
            return true
        }
        return startHostInvoke(
            request.copy(params = request.params - HOST_INVOKE_DEADLINE_PARAM),
            deadlineMs?.let { saturatingAdd(engineElapsedUs(), msToUs(it)) },
        )
    }

    /**
     * The start itself, which an invocation the document begins and one a
     * restore begins again both go through: record the request, hand it to the
     * host, arm the deadline at [deadlineAtUs] (a moment of the engine's clock),
     * and take a completion the host reported at once.
     *
     * `false` when no invoker is registered.
     *
     * A start the document makes is numbered on from the count of its
     * `<invoke>`; a restart keeps the number the saved state gave it, whose
     * count the restore carried on, since it repeats that start rather than
     * making another (docs/adr/0107, D4).
     */
    private fun startHostInvoke(request: HostInvokeRequest, deadlineAtUs: Long?): Boolean {
        val handler = hostInvokerFor(request.processorType) ?: return false
        val token = nextHostInvokeToken++
        val start = if (request.restarted) {
            request.start
        } else {
            ((hostInvokeStarts[request.invokeId] ?: 0L) + 1L).also { hostInvokeStarts[request.invokeId] = it }
        }
        // Each request names the session that made it, so a host that serves a
        // type to part of the tree only can refuse the rest (docs/adr/0045).
        val started = request.copy(token = token, sessionId = sessionIdentity, start = start, incarnation = incarnation)
        startedHostInvokes[started.processorType to started.invokeId] = StartedHostInvoke(token, started)
        if (deadlineAtUs != null) {
            scheduledSends.add(
                ScheduledSendEntry(
                    fireTimeUs = deadlineAtUs,
                    sequenceNum = schedulerSequence++,
                    sendId = "",
                    event = null,
                    metadata = EventMetadata.EMPTY,
                    hostInvokeDeadline = HostInvokeDeadline(started.processorType, started.invokeId, token)
                )
            )
            scheduledSends.sortWith(compareBy<ScheduledSendEntry> { it.fireTimeUs }.thenBy { it.sequenceNum })
        }
        val response = handler(HostInvokeEvent(start = started))
        val refusal = response?.refusal
        if (refusal != null) {
            // §scxml-6.4.1: the host could not start it, so it never started —
            // taken back out of the running set with its deadline dropped, and
            // the element's error raised with what the host said.
            startedHostInvokes.remove(started.processorType to started.invokeId)
            dropHostInvokeDeadline(token)
            // The host's refusal is the event's data as the host wrote it: the
            // host owns the shape of what it refuses with, as a peer owns the
            // status of its reply (docs/adr/0106 #111), so it is not wrapped in
            // a code of the engine's vocabulary.
            resolveEventByName("error.execution")?.let { enqueueInternal(it, EventMetadata.platform(refusal)) }
            return true
        }
        val doneData = response?.doneData
        if (doneData != null) {
            // §scxml-6.4: a completion the host reported NOW takes the same
            // door as one it reports later, so the two cannot disagree about
            // whether the invocation is over.
            completeHostInvoke(started.processorType, started.invokeId, token, doneData)
        }
        return true
    }

    /**
     * Start the invocations a restore re-armed, as the macrostep's start would
     * start ones the document had just entered (§scxml-6.4).
     *
     * A deadline that came due while the machine was away ends the invocation
     * without a start: the host is not asked to begin what it would be told to
     * stop at once, and the document receives the `error.invoke` the deadline
     * raises. An invoker that is not registered by now is the same error a
     * document's own start gets.
     */
    private fun startRestoredHostInvokes() {
        if (restoredHostInvokes.isEmpty()) return
        val restored = restoredHostInvokes.toList()
        restoredHostInvokes.clear()
        for (invocation in restored) {
            val request = invocation.request
            // A request SCE sends on the document's behalf (a Mesh request) may already
            // have reached its peer, which would act on it twice if it were sent again,
            // and the router that carried it is gone with the process that saved it. It
            // is not started: the document is told the call was interrupted, and sends a
            // new one if it means to ask again.
            val sentBySce = isReservedType(request.processorType)
            val deadline = invocation.deadline
            when {
                deadline == RestoredDeadline.Passed -> raiseHostInvokeFailure(request.invokeId, "deadline")
                sentBySce -> raiseHostInvokeFailure(request.invokeId, "interrupted")
                else -> {
                    val at = (deadline as? RestoredDeadline.At)?.atUs
                    if (!startHostInvoke(request, at)) {
                        resolveEventByName("error.execution")?.let {
                            raisePlatformError(
                                it,
                                ErrorReason.PROCESSOR_UNREGISTERED,
                                "<invoke> names an invoker the host declared but never registered"
                            )
                        }
                    }
                }
            }
        }
    }

    /**
     * Tell the document an invocation did not finish: `error.invoke.<id>`, or the
     * generic `error.invoke` when it names no specific one, with `_event.invokeid`
     * set and `_event.data` the string [reason] — `"deadline"` when its deadline
     * passed, `"interrupted"` when a restore found a call it must not send again.
     */
    private fun raiseHostInvokeFailure(invokeId: String, reason: String) {
        val name = ERROR_INVOKE_PREFIX + invokeId
        val expired = resolveArrivingEvent(name) ?: return
        // The JSON spelling of the string, as every other backend carries it.
        // §scxml-5.10: `_event.name` is the specific name, whichever descriptor of
        // the document (`error.invoke.<id>`, `error.invoke`, `error`) it was matched
        // through.
        send(
            expired,
            EventMetadata(
                type = "external",
                data = "\"$reason\"",
                invokeId = invokeId,
                name = arrivalNameOf(expired, name),
            ),
        )
    }

    /**
     * §scxml-6.4: a host-run invocation finished; raise its
     * `done.invoke.<invokeId>` with [doneData] as `_event.data`.
     *
     * [token] is the one the invocation's start request carried. The
     * completion is accepted only while that start is still running, and
     * accepting it ends the invocation, so it is accepted at most once and the
     * state's exit no longer cancels it. Returns `false` — raising nothing —
     * for a completion of an invocation that was cancelled, already completed,
     * or restarted since (a stale token): §scxml-6.4 has the processor ignore
     * what a cancelled process sends, and a restarted `<invoke>` is a
     * different process under the same id.
     *
     * This is the only way a host-run invocation's `done.invoke` reaches the
     * document. One raised through the ordinary external-event API skips the
     * check above, so the engine refuses it when it is dequeued.
     *
     * [origin] is the completion's `_event.origin` and `_event.origintype`
     * (§scxml-5.10.1), for a host whose invocation stands for another party it
     * can name, in the host's own terms (docs/adr/0090, section 2): its
     * declared type and the address a `<send>` of that type reaches the party
     * at — as a Mesh router's `sce:mesh-rpc` stands for the peer that answered
     * (`mesh://<peer>`, SCE_MESH.md §mesh-9.5). `null` for a host that names no
     * party, and then both fields read empty: the engine never fills in the
     * SCXML processor's type for a host.
     *
     * An owner-thread operation: a host whose invocation finishes on a thread
     * of its own posts an [InboxInput.HostInvokeEnding] to [inbox] instead, and
     * the owner applies it with this call at its next macrostep boundary.
     */
    fun completeHostInvoke(
        processorType: String,
        invokeId: String,
        token: Long,
        doneData: String,
        origin: EventOrigin? = null,
    ): Boolean {
        requireOwner("completeHostInvoke")
        return endHostInvoke(processorType, invokeId, token, failed = false, doneData, origin)
    }

    /**
     * §scxml-6.4: a host-run invocation failed; raise its
     * `error.invoke.<invokeId>` — or the generic `error.invoke` when the
     * document names no specific one — with [errorData] as `_event.data`.
     *
     * The same door as [completeHostInvoke], and the same rules: accepted
     * only while start [token] is still running, ending the invocation, so a
     * run ends once — by success, failure or deadline, whichever comes first.
     * Returns `false`, raising nothing, for an invocation that was cancelled,
     * already ended, or restarted since. An owner-thread operation, posted from
     * another thread as [completeHostInvoke] is.
     */
    fun failHostInvoke(
        processorType: String,
        invokeId: String,
        token: Long,
        errorData: String,
        origin: EventOrigin? = null,
    ): Boolean {
        requireOwner("failHostInvoke")
        return endHostInvoke(processorType, invokeId, token, failed = true, errorData, origin)
    }

    /**
     * [completeHostInvoke] for an invocation of the session [sessionId], this
     * machine or a running descendant of it: the host ends an invocation of any
     * session of its tree through the machine it holds, by the session's id (the
     * request's [HostInvokeRequest.sessionId]) and the start's token
     * (docs/adr/0045, section 3). The session takes the event when its parent next
     * drives it.
     *
     * `false`, raising nothing, for a session the tree does not hold and for a
     * start that session is not running.
     *
     * An owner-thread operation, posted from another thread as an
     * [InboxInput.HostInvokeEnding] naming the session, which goes straight to
     * that session's inbox. In the coroutine mode a child session runs a loop of
     * its own and is its own owner, so an ending for it or for a session below
     * it is posted to the inbox of the session it names, and the answer is
     * whether that inbox took it; the token check is made there.
     */
    fun completeHostInvokeIn(
        sessionId: String,
        processorType: String,
        invokeId: String,
        token: Long,
        doneData: String,
        origin: EventOrigin? = null,
    ): Boolean {
        requireOwner("completeHostInvokeIn")
        return endHostInvokeIn(
            InboxInput.HostInvokeEnding(
                sessionId = sessionId,
                processorType = processorType,
                invokeId = invokeId,
                token = token,
                done = true,
                data = doneData,
                origin = origin,
            ),
            sessionId,
        )
    }

    /** [failHostInvoke] for an invocation of the session [sessionId], as [completeHostInvokeIn] ends one. */
    fun failHostInvokeIn(
        sessionId: String,
        processorType: String,
        invokeId: String,
        token: Long,
        errorData: String,
        origin: EventOrigin? = null,
    ): Boolean {
        requireOwner("failHostInvokeIn")
        return endHostInvokeIn(
            InboxInput.HostInvokeEnding(
                sessionId = sessionId,
                processorType = processorType,
                invokeId = invokeId,
                token = token,
                done = false,
                data = errorData,
                origin = origin,
            ),
            sessionId,
        )
    }

    /**
     * The one body behind [completeHostInvokeIn] and [failHostInvokeIn]: [ending]
     * on the session [sessionId] names, from this session's owner, between its
     * macrosteps. A session this owner drives is reached by the walk and ends the
     * invocation through its own chokepoint; past a child that runs a loop of its
     * own, the ending is posted to the inbox of the session it names.
     */
    private fun endHostInvokeIn(ending: InboxInput.HostInvokeEnding, sessionId: String): Boolean {
        val holder = sessionReached(sessionId) ?: return false
        if (holder !== this && holder.runsItsOwnLoop) return postToInbox(ending)
        return holder.endHostInvoke(
            ending.processorType,
            ending.invokeId,
            ending.token,
            failed = !ending.done,
            ending.data,
            ending.origin,
        )
    }

    /**
     * The running session named [id] in the tree this machine is the root of, as
     * far as this session's owner reaches: this machine, or a descendant whose id
     * is its parent's and a `.` in front of the rest (the ids being tree paths,
     * docs/adr/0045). A child that has ended is no session the tree holds.
     *
     * A child that runs a loop of its own (the coroutine mode) is another owner,
     * so the walk stops at it: it is answered for its own id and for every id
     * below it, and nothing of its own state is read here. Its id was given where
     * it was built ([adoptChild]), before its loop started.
     */
    private fun sessionReached(id: String): StateMachineEngine<*, *>? {
        val own = sessionIdentity
        if (own == id) return this
        if (own.isEmpty() || !id.startsWith("$own.")) return null
        for (entry in activeInvokes.values) {
            val child = entry.child
            if (child.isInFinalState) continue
            if (!child.runsItsOwnLoop) {
                child.sessionReached(id)?.let { return it }
                continue
            }
            val childId = child.assignedSessionId ?: continue
            if (id == childId || id.startsWith("$childId.")) return child
        }
        return null
    }

    /** The one body behind a host-run invocation's completion and failure. */
    private fun endHostInvoke(
        processorType: String,
        invokeId: String,
        token: Long,
        failed: Boolean,
        data: String,
        origin: EventOrigin?,
    ): Boolean {
        val key = processorType to invokeId
        if (startedHostInvokes[key]?.token != token) return false
        startedHostInvokes.remove(key)
        dropHostInvokeDeadline(token)
        // Under the id the AUTHOR wrote a transition for, or — §scxml-3.12.1 —
        // the generic event its descriptor matches when the document names no
        // specific one, as an SCXML child's completion does.
        // §scxml-5.10.1: it is an event of the invocation, so
        // `_event.invokeid` is that same id.
        val name = (if (failed) ERROR_INVOKE_PREFIX else DONE_INVOKE_PREFIX) + invokeId
        val ended = resolveArrivingEvent(name)
        if (ended != null) {
            send(
                ended,
                EventMetadata(
                    type = "external",
                    data = data,
                    // docs/adr/0090, section 2: the pair the host named, or none,
                    // and no sender: the host is no session of this tree.
                    origin = origin,
                    invokeId = invokeId,
                    hostInvokeToken = token,
                    // §scxml-5.10: the specific name, whichever descriptor of the
                    // document (`done.invoke.<id>`, `done.invoke`, `done`) it was
                    // matched through.
                    name = arrivalNameOf(ended, name),
                ),
            )
        }
        return true
    }

    /**
     * §scxml-6.4: stop a host-run invocation whose state has exited.
     *
     * Unconditional from the emitted exit chain; the engine knows whether the
     * invocation is still running and stays silent when it never started or
     * already completed. Public because the exit chain is not the only way an
     * invocation ends — a host that tears its own session down needs to say
     * so. An owner-thread operation.
     */
    fun cancelHostInvoke(processorType: String, invokeId: String): Boolean {
        requireOwner("cancelHostInvoke")
        // One a restore re-armed and has not started again was never started by
        // this engine, so there is nothing to tell the host to stop.
        restoredHostInvokes.removeAll { it.request.processorType == processorType && it.request.invokeId == invokeId }
        val token = startedHostInvokes.remove(processorType to invokeId)?.token ?: return false
        dropHostInvokeDeadline(token)
        return deliverHostInvokeCancel(processorType, invokeId, token)
    }

    /** Tell the host to stop start [token] of [invokeId]. */
    private fun deliverHostInvokeCancel(processorType: String, invokeId: String, token: Long): Boolean {
        val handler = hostInvokerFor(processorType) ?: return false
        handler(HostInvokeEvent(cancel = HostInvokeCancel(processorType, invokeId, token)))
        return true
    }

    /**
     * The deadline of a host-run invocation start came due. If that start is
     * still running, end it: the host is told to stop, and the document
     * receives `error.invoke.<id>` — or the generic `error.invoke` when it names
     * no specific one — with `_event.invokeid` set and `_event.data` the string
     * `"deadline"`.
     *
     * Through the same door a completion takes, so exactly one of the two
     * happens: a completion that arrives afterwards finds nothing, and a
     * deadline that fires after a completion finds nothing either.
     */
    private fun expireHostInvoke(deadline: HostInvokeDeadline) {
        val key = deadline.processorType to deadline.invokeId
        if (startedHostInvokes[key]?.token != deadline.token) return
        startedHostInvokes.remove(key)
        if (!deliverHostInvokeCancel(deadline.processorType, deadline.invokeId, deadline.token)) return
        raiseHostInvokeFailure(deadline.invokeId, "deadline")
    }

    /**
     * §scxml-6.2: dispatch a host-served `<send>` and raise, in order,
     * every event the handler says the act produced.
     *
     * With no handler registered this answers `null` and the generated site
     * raises `error.execution`, the same outcome an undeclared type produces.
     * That is the point: the document asked for an act, and from its side "no
     * processor implements this type" and "the processor was never wired up"
     * are one fact. Reporting them differently would make a wiring mistake
     * look like a document error, or worse, look like success. An empty list
     * is a success.
     *
     * §scxml-C-1: a reply from outside the machine arrives on the external
     * queue, like any event the host raises — resolved by name, so a reply
     * naming an event this machine does not declare is dropped exactly as any
     * such event is.
     */
    protected fun performHostSend(request: HostSendRequest): List<HostSendResponse>? {
        val handler = hostProcessors[request.processorType] ?: return null
        val replies = handler(request)
        for (reply in replies) {
            if (reply.eventName.isEmpty()) continue
            // docs/adr/0090, section 2: the reply carries the pair the host named
            // for it, or none, and no sender.
            sendByNameWithData(reply.eventName, reply.eventData, reply.origin, sender = null)
        }
        return replies
    }

    /**
     * §scxml-6.2.4 + §scxml-6.2.5: arm a host-served `<send delay>`, to be
     * performed when the delay elapses.
     *
     * The delayed twin of [performHostSend], called by the generated send site
     * in its place when the document wrote a `delay`. §scxml-6.2.4 makes the
     * wait a property of the send and not of the processor it named, so the two
     * differ in WHEN the act happens and in nothing else — including the
     * §scxml-6.2 report owed when nobody performs it, which the drain makes at
     * the deadline.
     *
     * The act lands in the same queue [scheduleSend] uses, so [cancelSend]
     * drops it (§scxml-6.3) and the next-deadline query counts it.
     *
     * A non-positive delay is performed at once, matching [scheduleSend]: a
     * `delay="0s"` is not a deferral and the document must not need a tick to
     * see it.
     */
    protected fun scheduleHostSend(sendId: String, delayUs: Long, request: HostSendRequest) {
        if (delayUs <= 0) {
            performDeferredHostSend(request)
            return
        }
        cancelSend(sendId)
        scheduledSends.add(
            ScheduledSendEntry(
                fireTimeUs = saturatingAdd(engineElapsedUs(), delayUs),
                sequenceNum = schedulerSequence++,
                sendId = sendId,
                event = null,
                metadata = EventMetadata.EMPTY,
                hostSend = request
            )
        )
        scheduledSends.sortWith(compareBy<ScheduledSendEntry> { it.fireTimeUs }.thenBy { it.sequenceNum })
    }

    /**
     * §scxml-6.2 + §scxml-6.2.4: perform a host-served send whose delay has
     * elapsed, and report it if nobody did.
     *
     * The immediate path raises `error.execution` at the send site, which knows
     * the document's event enum. A deferred one cannot: that site returned when
     * the send was armed, so the engine owes the report — and it can make it,
     * because [resolveEventByName] is the same lookup [performHostSend] already
     * uses to turn a handler's replies into events. A document that declares no
     * `error.execution` transition resolves nothing and nothing is raised,
     * which is what the generated site's own template guard does.
     *
     * Without this, a wiring mistake on a delayed send is perfect silence: the
     * act never happens, nothing says so, and the document goes on waiting for
     * a reply that has nobody left to come from.
     */
    private fun performDeferredHostSend(request: HostSendRequest) {
        // §scxml-C-2 + §scxml-6.2.4: a delayed BasicHTTP send waits in this
        // queue as a host-served one does, and its deadline performs the POST
        // the immediate send would have made.
        if (request.processorType == IoProcessors.BASIC_HTTP_PROCESSOR) {
            performHttpSend(request.target, request.eventName, request.content, request.params, request.sendId)
            return
        }
        if (performHostSend(request) != null) return
        if (hasEventProcessor(request.processorType)) return
        val event = resolveEventByName("error.execution") ?: return
        // The same sentence, queue and classification the immediate site uses.
        // One wording for one fact: a consumer must not have to know whether
        // the send it wrote carried a delay. §scxml-6.2.4 + §scxml-5.10 (test 332): the
        // error event MUST carry the sendid, and a deferred send always has one
        // — the scheduler needed it to be cancellable.
        raisePlatformError(
            event,
            ErrorReason.PROCESSOR_UNREGISTERED,
            "<send type='${request.processorType}'> names a processor the host declared but never registered",
            request.sendId
        )
    }

    // --- Sync Execution (C++ AOT StaticExecutionEngine pattern) ---

    private var syncMode = false

    /**
     * The [SceClock] this engine judges `<send delay>` deadlines against —
     * §scxml-6.2.2's "how long the processor should wait before dispatching".
     *
     * Defaults to [MonotonicClock], which is the wall clock and what a
     * production host wants. Install a [ManualClock] instead to own time
     * outright — a simulation, a replay, a discrete-event scheduler and a
     * deterministic test all need the engine to advance only when they say so
     * — and then drive the machine with [advanceTimeUs] or [advanceTimeMs].
     *
     * Must be installed before [initialize]: the entry configuration's
     * `<onentry>` can arm delayed sends, and swapping the clock under deadlines
     * already computed from another one would leave the queue holding two
     * incomparable time bases.
     */
    var clock: SceClock = MonotonicClock()
        set(value) {
            check(!syncMode) {
                "the clock must be installed before initialize(): this engine has " +
                    "already armed its entry configuration against the previous one, " +
                    "and deadlines from two clocks do not compare"
            }
            field = value
        }

    /**
     * The reading [clock] gave when the current turn began, in microseconds, or
     * `null` between turns. See [beginTurn].
     */
    private var turnNowUs: Long? = null

    /**
     * §scxml-3.13: what time it is, for everything this turn arms or judges.
     *
     * The clause executes a microstep's executable content as one unit, and a
     * macrostep as a chain of those, so "now" is a property of the turn the
     * engine is in rather than of the statement asking. Between turns there is
     * no turn to be a property of, and the host's queries
     * ([timeUntilNextScheduledUs], [nowUs]) read the clock live.
     */
    private fun engineElapsedUs(): Long = turnNowUs ?: clock.elapsedUs()

    /**
     * Open a turn: take the single [clock] reading everything inside it uses.
     *
     * Returns whether this call is the one that opened it, which [endTurn]
     * needs so a nested entry point does not close the outer turn early.
     *
     * §scxml-6.2.2 makes a delay the wait the DOCUMENT asks for — "how long
     * the processor should wait before dispatching the message". Time the host
     * spent descheduled between two statements of one microstep is not part of
     * any delay the document wrote, so it must not reach the deadline.
     *
     * Reading the clock per statement instead was two defects at once, both
     * measured on this backend 2026-08-20:
     *
     * - Two `<send delay>`s executed by one `<onentry>` took a reading each,
     *   so a host descheduled between them by more than the gap between their
     *   delays got the later send's deadline first — and the engine then
     *   dispatched, and the document's `<cancel>` arrived after the event it
     *   named. Which of two events the author ordered arrives first became a
     *   fact about the host's scheduler.
     * - The dispatch loop in [tick] re-read it on every pass, so a tick slow
     *   enough to cross the next deadline dispatched that entry too, then the
     *   one after it — the engine chasing deadlines its own slowness created,
     *   in a loop the host cannot get between.
     *
     * Neither is reachable from a clock that is read once per turn. The
     * virtual-clock backends never had either, which is why no fixture found
     * them: a clock that only moves when the host moves it cannot move between
     * two readings taken inside one turn.
     */
    private fun beginTurn(): Boolean {
        if (turnNowUs != null) return false
        startTurn(clock.elapsedUs())
        return true
    }

    /**
     * Open a turn at [nowUs]: the one reading everything inside it uses, and the
     * sample the machine takes of it ([openTurn]), in the whole milliseconds of
     * that same reading.
     */
    private fun startTurn(nowUs: Long) {
        turnNowUs = nowUs
        openTurn(nowUs / 1000)
    }

    /** Close a turn opened by [beginTurn]. */
    private fun endTurn(opened: Boolean) {
        if (opened) turnNowUs = null
    }

    /**
     * Take the sample a turn reads, as the engine opens it (docs/adr/0172, D2 and
     * D3): [nowMs] is the whole milliseconds of the clock reading every deadline
     * of the turn is judged against, which `_x.now_ms` reads, and each input the machine declares is
     * asked of its host once, here, and read from the sample by every guard and
     * expression of the turn. A machine that reads neither takes nothing.
     */
    protected open fun openTurn(nowMs: Long) {}

    private data class ScheduledSendEntry(
        val fireTimeUs: Long,
        val sequenceNum: Long,
        val sendId: String,
        val event: Any?,
        val metadata: EventMetadata,
        /**
         * §scxml-6.2.4: where this entry delivers when it comes due, for a send
         * whose target is not this machine's own external queue. Null for an
         * entry that joins the external queue (or performs [hostSend] /
         * [hostInvokeDeadline]).
         */
        val route: ScheduledRoute? = null,
        /**
         * §scxml-6.2.5: the host-served send this entry PERFORMS when it comes
         * due, instead of delivering [event]. Null for every other entry.
         *
         * §scxml-6.2.4 makes a `delay` a property of the SEND and not of the
         * processor it named, so a host-served send carrying one is an ordinary
         * delayed send whose delivery happens to be somebody else's. Keeping it
         * in THIS queue is what makes that true in practice: one deadline order
         * across every kind of delayed send, one `<cancel sendid>` path, one
         * answer from the next-deadline query. A delayed BasicHTTP send is such
         * an entry too, carrying the BasicHTTP type (§scxml-C-2).
         */
        val hostSend: HostSendRequest? = null,
        /**
         * The deadline of one start of a host-run invocation, judged when this
         * entry comes due. In this queue for the reason [hostSend] is. Its
         * [sendId] is empty and no `<cancel>` reaches it — a deadline is the
         * engine's, not the document's — so it leaves by firing or through
         * [dropHostInvokeDeadline].
         */
        val hostInvokeDeadline: HostInvokeDeadline? = null
    )

    /**
     * §scxml-6.2.4 + §scxml-C-1: the target a delayed send resolved when it
     * was performed. A delay postpones a send; it does not change where it
     * goes — so the route is fixed at send time and delivered to at fire time,
     * and a target no longer there by then is reported to the sender as
     * `error.communication`.
     */
    private sealed interface ScheduledRoute {
        /** `#_internal`: the entry's event joins this machine's internal queue. */
        data object InternalQueue : ScheduledRoute

        /**
         * `#_<invokeid>`: the named invocation, if it is still running when the
         * entry comes due. [unreachable] is the sender's `error.communication`
         * event, raised when it is not.
         */
        data class Invocation(
            val invokeId: String,
            val eventName: String,
            val eventData: String,
            val unreachable: Any?,
        ) : ScheduledRoute

        /**
         * `#_parent`: the session that invoked this one. [unreachable] is
         * raised when there is none (§scxml-C-1).
         */
        data class Parent(val eventName: String, val eventData: String, val unreachable: Any?) : ScheduledRoute

        /**
         * A child session named by its id — its published location (§scxml-C-1)
         * — if it is still running when the entry comes due; [unreachable] as
         * for [Invocation].
         */
        data class Session(
            val sessionId: String,
            val eventName: String,
            val eventData: String,
            val unreachable: Any?,
        ) : ScheduledRoute
    }

    /** Which start of which host-run invocation a scheduled deadline ends. */
    private data class HostInvokeDeadline(val processorType: String, val invokeId: String, val token: Long)

    private val scheduledSends = mutableListOf<ScheduledSendEntry>()

    /**
     * Drop the pending deadline of host-run start [token], whose invocation
     * ended another way — completed or cancelled. Leaving it would keep a host
     * ticking toward a deadline that can no longer do anything.
     */
    private fun dropHostInvokeDeadline(token: Long) {
        scheduledSends.removeAll { it.hostInvokeDeadline?.token == token }
    }

    /**
     * A reading plus a wait, both non-negative and in one unit, held at
     * [Long.MAX_VALUE]: a deadline may be as large as that itself, and a wrapped
     * sum would put it in the past and end the invocation at once.
     */
    private fun saturatingAdd(now: Long, wait: Long): Long =
        if (wait > Long.MAX_VALUE - now) Long.MAX_VALUE else now + wait

    /**
     * A non-negative count of milliseconds in the microseconds every reading of
     * [clock] is, held at [Long.MAX_VALUE] where the product would pass it.
     */
    private fun msToUs(ms: Long): Long = if (ms > Long.MAX_VALUE / 1000) Long.MAX_VALUE else ms * 1000

    /**
     * A non-negative wait of [us] microseconds in whole milliseconds, rounded
     * up: a saved due is a wall-clock millisecond, the finest two hosts agree
     * on, and a wait rounded down would deliver a restored send before its
     * delay.
     */
    private fun usToMsCeil(us: Long): Long = us / 1000 + (if (us % 1000 > 0) 1 else 0)
    private var schedulerSequence = 0L

    // --- Lifecycle ---

    private var job: Job? = null
    private var engineScope: CoroutineScope? = null

    /**
     * The monitor the coroutine mode's macrosteps and [stop] / [cleanup] share.
     *
     * This engine's state — the configuration, the queues, the delayed sends —
     * belongs to the one coroutine that runs its macrosteps, and none of it is
     * thread-safe. [stop] is called from the host's thread, and cancelling the
     * coroutine does not interrupt a macrostep that is running, so it used to
     * clear that state beside the thread still working on it: a hosted run
     * failed with a `NullPointerException` out of a sort of [scheduledSends]
     * that [stop] had just emptied. Everything the coroutine does between two
     * suspensions is done holding this, and so is the teardown.
     */
    private val macrostepLock = Any()

    /**
     * Run [block], one stretch of the coroutine mode's loop between two
     * suspensions, holding [macrostepLock] and only if the coroutine [running]
     * it has not been cancelled.
     *
     * [stop] cancels the coroutine before it asks for the lock, so a stretch
     * that starts after the teardown has begun finds the cancellation here and
     * touches nothing: it would otherwise run a macrostep on a machine already
     * torn down, taking an event that [stop] was clearing.
     */
    private fun <T> underMacrostepLock(running: CoroutineContext, block: () -> T): T =
        withMacrostepLock(macrostepLock) {
            running.ensureActive()
            block()
        }

    /**
     * Whether the state machine has reached a final state.
     *
     * Guaranteed to be visible only after [currentState] reflects the final state.
     * This ordering is enforced by [markFinalStateReached] + the deferred flush
     * at the end of every microstep, preventing observers from seeing
     * isInFinalState=true while currentState still points to the source state.
     */
    @Volatile
    var isInFinalState: Boolean = false
        private set

    /**
     * §scxml-D-enterStates: the top-level `<final>` the run ended in, or null
     * while it is still running, when a host [stop] ended it elsewhere, or
     * before it started. Cleared when a run starts, not when it stops.
     *
     * The one answer to "where did this run end". It is recorded when the run
     * ends, so it does not depend on what the configuration holds afterwards —
     * the exit that ends the run leaves the configuration empty, as Appendix
     * D's exitInterpreter does. Non-null exactly when [isInFinalState] is true.
     */
    @Volatile
    var terminalState: S? = null
        private set

    /**
     * Pending final state flag, set by generated onEntry() code via
     * [markFinalStateReached]. Flushed to [isInFinalState] once the microstep
     * that entered the final state has updated _currentState.value.
     */
    private var pendingFinalState: Boolean = false

    /**
     * §scxml-3.1.2: external events no transition matched, and the most recent
     * of them. See [discardedExternalEvents] and [lastDiscardedEvent].
     */
    private var discardedExternalEventCount: Int = 0
    private var lastDiscarded: E? = null

    /**
     * §scxml-B-2-8-1: deliveries whose payload announced structure and that
     * the datamodel could not read as one, and the most recent of them. See
     * [undecodablePayloads] and [lastUndecodablePayload].
     */
    private var undecodablePayloadCount: Int = 0
    private var lastUndecodable: E? = null

    /**
     * §scxml-3.13: external events this machine never looked at, because it
     * had already reached a top-level final state, and the most recent of
     * them. See [unseenExternalEvents] and [lastUnseenEvent].
     */
    private var unseenExternalEventCount: Int = 0
    private var lastUnseen: E? = null

    /**
     * §scxml-3.12.2: `error.*` events this engine raised that no transition
     * matched, and the most recent of them. See [unhandledErrorEvents] and
     * [lastUnhandledError].
     */
    private var unhandledErrorEventCount: Int = 0
    private var lastUnhandledErrorEvent: E? = null

    /**
     * §scxml-3.12.2: the drain is executing a transition an `error.*` event
     * selected, which is the state in which a newly raised error is a link in
     * a chain rather than a first failure, plus how long that chain is and
     * what the engine refused because of it. See [errorCascadeEvents].
     */
    private var handlingErrorEvent: Boolean = false
    private var errorCascadeDepth: Int = 0
    private var errorCascadeEventCount: Int = 0
    private var lastErrorCascade: E? = null

    /**
     * Macrosteps stopped at [MAX_MACROSTEP_MICROSTEPS] with the chain still
     * going, the state the drain was in when that last happened, and whether
     * the macrostep now in progress is already one of them. See
     * [truncatedMacrosteps].
     *
     * The flag exists because the drain is reached more than once per
     * macrostep; without it each caller would get a fresh budget and each
     * refusal would be counted separately. It is cleared where the algorithm
     * starts a macrostep, which is the external dequeue.
     */
    private var truncatedMacrostepCount: Int = 0
    private var lastTruncatedMacrostep: S? = null
    private var macrostepTruncated: Boolean = false

    /**
     * The budget of one invocation of the main event loop, the invocations this
     * engine handed back with an external event still queued, and the event at
     * the head of the queue when that last happened. See
     * [truncatedEventChains].
     */
    private var maxExternalEventsPerCallValue: Int = DEFAULT_MAX_EXTERNAL_EVENTS_PER_CALL
    private var truncatedEventChainCount: Int = 0
    private var lastTruncatedEventValue: E? = null

    /**
     * The clock reading the scheduler pops of entries due AT it are counted
     * against, and how many have been — the same-instant bound of rule 5 in the
     * contract. See [promoteNextDueSend].
     */
    private var poppedDueAtReadingMs: Long = -1L
    private var poppedDueAtReading: Int = 0

    /**
     * Microsteps taken by the macrostep now in progress, against
     * [MAX_MACROSTEP_MICROSTEPS].
     *
     * A field rather than a local, for the reason Appendix D's loop is one
     * loop: the eventless branch and the internal-event branch take turns
     * inside a single macrostep, so a counter that lives in either one alone
     * bounds only half of it.
     */
    private var macrostepMicrostepsTaken: Int = 0
    /** The most microsteps one macrostep takes, see [setMaxMicrostepsPerMacrostep]. */
    private var maxMicrostepsPerMacrostep: Int = MAX_MACROSTEP_MICROSTEPS

    /**
     * §scxml-3.7: Mark that a top-level final state has been entered.
     *
     * Called from generated [onEntry] code. The actual [isInFinalState] flag
     * is deferred until [_currentState] is updated, so that observers never
     * see isInFinalState=true with a stale currentState value.
     */
    protected fun markFinalStateReached() {
        pendingFinalState = true
    }

    /**
     * §scxml-5.5 + 6.3.1: Stashed `<donedata>` payload for the top-level
     * `<final>` that ended this machine. The parent invoker reads it back via
     * [donedataAtFinal] in [startInvoke]'s completion callback and threads it
     * onto the emitted `done.invoke.<id>._event.data`.
     *
     * C++ AOT parity: mirrors `StaticExecutionEngine::stashDonedataAtFinal` /
     * `donedataAtFinal()`. Compound-state finals emit `done.state.<parent>`
     * with the payload carried directly on the event metadata and so do not
     * route through this field.
     */
    private var donedataAtFinal: String = ""

    /**
     * Called from generated [onEntry] code when a top-level `<final>` with
     * `<donedata>` is entered. The evaluated payload is held on the engine
     * until the invoking parent emits `done.invoke.<id>`.
     */
    protected fun stashDonedataAtFinal(data: String) {
        donedataAtFinal = data
    }

    /**
     * §scxml-5.5 + 6.3.1: Readback for the parent's invoke completion
     * callback. Empty string when the terminal `<final>` had no `<donedata>`.
     */
    fun donedataAtFinal(): String = donedataAtFinal

    // --- Generated Code Overrides ---

    /**
     * Initial state of the state machine.
     *
     * §scxml-3.2: Resolved from the `initial` attribute to the atomic state it
     * leads to. It is what [currentState] reports before the machine has
     * entered anything; the initial configuration itself is entered from
     * [documentInitialTargets].
     */
    abstract val initialState: S

    /**
     * Whether driving this machine needs the scheduler to be polled.
     *
     * `true` when the document carries a delayed `<send>` — which the spec's
     * send section routes through the event scheduler — or an `<invoke>`d child
     * that does. It matters only in the synchronous mode
     * ([initialize] + [tick]): there `scheduleSend` records into a time-ordered
     * queue that nothing drains unless the host calls [tick], so a host that
     * never does waits forever with no error and no warning. Under [start] the
     * engine's own loop waits for the earliest waiting send and performs it, in
     * the same coroutine and under the same lock as every other macrostep
     * ([awaitNextExternalEvent]), so the host has nothing to arrange.
     *
     * `open` with a `false` default rather than `abstract` so a hand-written
     * machine keeps compiling; every generated machine declares it.
     */
    open val needsEventScheduler: Boolean = false

    /**
     * Whether the document sends to its parent session — a literal
     * `<send target="#_parent">` (§scxml-6.2.4) — the generate manifest's
     * `needs_parent`, read by [rootStartRefusal]. `open` with a `false`
     * default for the reason [needsEventScheduler] gives.
     */
    open val needsParent: Boolean = false

    /**
     * Whether a host running this machine as a ROOT — started by the host, not
     * by an `<invoke>` — should refuse to start it, and why; `null` when it
     * need not.
     *
     * §scxml-6.2.4: `#_parent` names the session that invoked this one, and
     * a root has none. [initialize] and [start] still run such a machine — each
     * such send then raises `error.communication`, which is the default. This
     * answers for a host that would rather not start it at all.
     */
    fun rootStartRefusal(): RootStartRefusal? =
        if (needsParent) RootStartRefusal.NeedsParent else null

    /**
     * [initialize], for a host that refuses to start a machine needing a
     * parent as a root ([rootStartRefusal]).
     *
     * It refuses for either of two reasons, and answers the refusal rather
     * than throwing it: [RootStartRefusal.NeedsParent] before anything is
     * established, and [RootStartRefusal.ScriptSession] for a machine whose
     * script session cannot be established (docs/adr/0096). A refusal starts
     * nothing: no state is entered and no executable content runs.
     */
    fun initializeAsRoot(): RootStartRefusal? {
        rootStartRefusal()?.let { return it }
        return try {
            initialize()
            null
        } catch (refused: ScriptSessionUnavailableException) {
            RootStartRefusal.ScriptSession(refused.failure)
        }
    }

    /**
     * [start], for a host that refuses to start a machine needing a parent as
     * a root ([rootStartRefusal]), refusing for the two reasons
     * [initializeAsRoot] does. A refusal starts nothing, and no coroutine is
     * launched for it.
     */
    fun startAsRoot(scope: CoroutineScope): RootStartRefusal? {
        rootStartRefusal()?.let { return it }
        return try {
            start(scope)
            null
        } catch (refused: ScriptSessionUnavailableException) {
            RootStartRefusal.ScriptSession(refused.failure)
        }
    }

    /**
     * §scxml-5.10: bind [event] as the `_event` the guards about to be
     * evaluated read.
     *
     * Called once per selection, before the first guard runs, and not for an
     * eventless selection, which has no event of its own. Generated code
     * overrides it for a machine whose guards read `_event`; the default is a
     * machine whose guards read nothing of it.
     */
    protected open fun bindCurrentEvent(event: E) {}

    /**
     * The per-state half of Appendix D's selectTransitions, the half only the
     * document can answer: the first of [state]'s OWN transitions, in document
     * order, that [event] enables and whose guard holds — for a `null` event,
     * its first eventless transition whose guard holds.
     *
     * The only place a guard is evaluated, and the only place a transition is
     * matched against an event. Everything else the selection does — the walk
     * from each atomic state up through its ancestors, the ordered set, the
     * conflict removal — is [Microstep.selectTransitions], written once for
     * every machine. A transition an ancestor owns is answered by asking the
     * ancestor, so it is reported under its own source and its own index.
     *
     * The answer is the document's own record of the transition; a generated
     * machine hands out objects it built once rather than a new one per event.
     */
    protected abstract fun firstEnabledTransition(state: S, event: E?): EnabledTransition<S, HistoryId>?

    /**
     * Run a state's entry actions.
     *
     * §scxml-3.8: `<onentry>` executable content; the invocations it owes,
     * deferred to the macrostep's end (§scxml-6.4); for a `<final>`, what
     * §scxml-3.7 does on entering one; and, when [isDefaultEntry], its
     * `<initial>` transition's content (§scxml-3.3).
     *
     * One state and nothing else. The engine has already added it to the
     * configuration, and which descendants and ancestors enter with it is the
     * entry set [Microstep.computeEntrySet] computed — so nothing here enters
     * another state. [isDefaultEntry] is the entry set's statesForDefaultEntry
     * answer, the one condition under which the `<initial>` content runs: a
     * compound state entered only as the ANCESTOR of a deeper target takes no
     * default, and neither does its content.
     */
    protected abstract fun onEntry(state: S, isDefaultEntry: Boolean)

    /**
     * Run a state's exit actions.
     *
     * §scxml-3.9: `<onexit>` executable content, and cancelling the
     * invocations the state started (§scxml-6.4).
     *
     * One state and nothing else. The engine has already recorded its
     * `<history>` children and removed it from the configuration, and the exit
     * set it belongs to is [Microstep.computeStatesToExit]'s — so nothing here
     * exits another state.
     */
    protected abstract fun onExit(state: S)

    /**
     * Execute the executable content of the transition that was SELECTED.
     *
     * §scxml-3.13: Executable content within `<transition>`, run by
     * [Microstep.executeTransitionContent] between the microstep's exits and
     * its entries, in the order the transitions were selected.
     *
     * ⚠ [transitionIndex] is not a convenience. Without it a generated
     * dispatch has to re-decide which transition ran by re-evaluating the same
     * `cond` the selection already evaluated, and a guard with a SIDE EFFECT
     * then answers differently the second time — measured 2026-08-30 on
     * `++v == 2`, where the machine took the transition and then executed the
     * other arm's content. The index is the selection's own answer, carried
     * forward instead of recomputed.
     *
     * ⚠⚠ No default, deliberately: a machine that could leave this out would
     * run a microstep with its transitions' content silently skipped.
     *
     * @param source the state that owns the transition
     * @param transitionIndex [EnabledTransition.transitionIndex] of the
     *        transition the selection returned — its position among
     *        [source]'s own transitions
     */
    protected abstract fun executeTransitionContent(source: S, transitionIndex: Int)

    /**
     * Take the transition [transitionIndex] of [source], one the selection
     * returned, before the microstep exits any state ([Microstep.takeTransitions]):
     * a branch of a test component removes what it matched from the round's
     * snapshot, writes its record in the test log, and holds a message its
     * content reads in the payload member of its record's event
     * (docs/SCE_TEST_PROFILE.md §4.4, P4 step 1, §12.3). The default takes
     * nothing: a statechart's transition has nothing to take.
     */
    protected open fun takeTransition(source: S, transitionIndex: Int) {}

    /**
     * §scxml-3.10.2: run a `<history>`'s default transition content.
     *
     * Run after the history's parent is entered (and after the parent's own
     * `<initial>` content), when the history was taken with nothing recorded —
     * the entry set's defaultHistoryContent answer. A history that restored
     * what it recorded runs nothing. The default is a machine with no
     * `<history>` that carries content.
     */
    protected open fun executeHistoryDefaultContent(history: HistoryId) {}

    // --- Document Structure ---
    //
    // What Appendix D's procedures read of the document, through [run]. The
    // defaults describe a flat machine — no compound state, no `<parallel>`,
    // no `<history>` — so a hand-written machine answers only what it has.

    /**
     * §scxml-3.3: the parent of a state in the hierarchy, or `null` when its
     * parent is the `<scxml>` element.
     */
    protected open fun parentOf(state: S): S? = null

    /**
     * Resolve a state ID string back to its State object.
     *
     * Override in generated code to map state IDs to sealed interface objects.
     * Used for the In() predicate and for the names a host journals.
     */
    protected open fun resolveState(stateId: String): S? = null

    /**
     * §scxml-3.3: whether the state is a `<state>` with child states — exactly
     * the states that have an initial transition. A `<parallel>` is not
     * compound: this is the set Appendix D's findLCCA chooses a domain from.
     */
    protected open fun isCompoundState(state: S): Boolean = false

    /** §scxml-3.4: whether the state is a `<parallel>`. */
    protected open fun isParallelState(state: S): Boolean = false

    /**
     * §scxml-3.7: whether the state is a `<final>` element — not whether it is
     * IN a final state; that is [isStateInFinalState].
     */
    protected open fun isFinalState(state: S): Boolean = false

    /**
     * §scxml-D-getChildStates: the state's `<state>`, `<parallel>` and
     * `<final>` children, in document order — for a `<parallel>`, its regions.
     */
    protected open fun childStatesOf(state: S): List<S> = emptyList()

    /**
     * §scxml-3.3: a compound state's initial transition target, as written —
     * the first child state when the document names none. The entry
     * procedures dereference a `<history>` among them.
     */
    protected open fun initialTargetsOf(state: S): List<EntryTarget<S, HistoryId>> = emptyList()

    /**
     * §scxml-3.2: the target of the document's own initial transition, as
     * written. The default is the flat machine's: [initialState] itself.
     */
    protected open val documentInitialTargets: List<EntryTarget<S, HistoryId>>
        get() = listOf(StateTarget(initialState))

    /**
     * §scxml-3.10: the state a `<history>` is declared in. The default is a
     * machine that declares no `<history>`, so no target list names one and
     * nothing asks; answering would mean inventing one.
     */
    protected open fun historyParentOf(history: HistoryId): S =
        error("${this::class.simpleName} declares no <history>; asked for the parent of $history")

    /**
     * §scxml-3.10.2: a `<history>`'s default transition target, as written.
     * The default is a machine that declares no `<history>`.
     */
    protected open fun historyDefaultTargetsOf(history: HistoryId): List<EntryTarget<S, HistoryId>> =
        error("${this::class.simpleName} declares no <history>; asked for the default of $history")

    /**
     * §scxml-3.10: the `<history>` children of [state], each with whether it is
     * a deep history. Read as [state] is exited, which is when Appendix D's
     * exitStates records what each of them stores.
     */
    protected open fun historiesOf(state: S): List<Pair<HistoryId, Boolean>> = emptyList()

    /**
     * §scxml-3.10: the id a saved state keys [history] by — its id in the
     * document. The default is a machine that declares no `<history>`, which no
     * saved state has anything to say of.
     */
    protected open fun historyIdOf(history: HistoryId): String =
        error("${this::class.simpleName} declares no <history>; asked for the id of $history")

    /**
     * The `<history>` a saved state keys by [historyId] (reverse of
     * [historyIdOf]), or `null` for an id this document does not declare.
     */
    protected open fun resolveHistory(historyId: String): HistoryId? = null

    /**
     * §scxml-D-enterStates: the state's position in document order, which is
     * also entry order; exit order is its reverse.
     */
    protected open fun documentOrderOf(state: S): Int = 0

    /**
     * Get the string state ID for a state object (reverse of resolveState).
     *
     * Override in generated code.
     */
    protected open fun stateIdOf(state: S): String = ""

    // --- Event Submission ---

    /**
     * Raise [event] on the external queue (non-suspending, fire-and-forget).
     *
     * An owner-thread operation in the synchronous mode. In the coroutine mode,
     * called off the engine's loop, it posts the event to [inbox], as it always
     * put it on the loop's channel; a host that needs to know whether it was
     * taken posts it there itself. After the machine reaches a final state the
     * event is not queued (§scxml-3.7) and is counted instead
     * ([unseenExternalEvents]).
     */
    fun send(event: E) {
        send(event, EventMetadata.EMPTY)
    }

    /**
     * §scxml-5.10: [send] with metadata (type, data, sendid, etc.).
     *
     * Used by generated send actions that need to attach event metadata.
     */
    fun send(event: E, metadata: EventMetadata) {
        raiseExternal(event, metadata, raisesOnOwner("send"))
    }

    /**
     * The one body of every external raise: on the owner, onto the external
     * queue; off it ([onOwner] false), into the inbox.
     */
    private fun raiseExternal(event: E, metadata: EventMetadata, onOwner: Boolean) {
        if (isInFinalState) {
            // The queue this would join is one nothing will drain again, and
            // the inbox is already closed, which would answer failure to a
            // caller that discards it. Counted instead, at the door, for the
            // same reason the loop counts what it abandons. See
            // [unseenExternalEvents]. An input the closing inbox held is told to
            // the inbox port as entering there ([InboxPort.enqueueBegins]).
            val port = inboxPort.takeIf { drainingInbox }
            port?.enqueueBegins(event, metadata, true)
            noteUnseenEvent(event)
            port?.enqueueEnds(event, metadata, true)
            return
        }
        if (onOwner) {
            enqueueExternal(QueuedEvent(event, metadata))
        } else {
            postToInbox(InboxInput.ExternalEvent(event, metadata))
        }
    }

    /**
     * Submit an event and suspend until the resulting state is available.
     *
     * Useful for testing: `val newState = sm.sendAndAwait(event)`.
     */
    suspend fun sendAndAwait(event: E): S {
        val before = _currentState.value
        send(event)
        // R1 fix: first{} is a terminal operator that completes after matching
        return _currentState.first { it != before }
    }

    // --- Lifecycle ---

    /**
     * §scxml-D-interpret: enter the initial configuration.
     *
     * Appendix D enters it as it enters any other set of states: the
     * document's initial transition — whose source is the `<scxml>` element —
     * handed to [Microstep.enterStates]. The targets are as written
     * ([documentInitialTargets]), so a multi-target or deep `initial` enters
     * exactly the states it names, and every compound state the entry reaches
     * only as an ancestor of one of them takes no default.
     *
     * The datamodel is declared first ([declareDatamodelOfStart]), in the
     * session the start established, so no state is entered before its
     * `<data>` is bound.
     */
    private fun enterInitialConfiguration() {
        declareDatamodelOfStart()
        // docs/adr/0115, D4: the entry into the initial configuration is the
        // run's first step.
        traceBegin(TraceStepKind.START, null)
        // §scxml-D-interpret: nothing is active yet.
        Microstep.enterStates(run, listOf(EntryTransition(null, documentInitialTargets)), emptyList())
        traceEnd()
    }

    /**
     * Declare the datamodel of this start ([declareDatamodel]), which takes
     * the values the invoke handed this machine, and clear them: they belong to
     * the invoke's start of this machine, so they are consumed by the start
     * that declares them, whether or not that declaration finished, and a
     * later start of the same object declares every `<data>` from its own value
     * ([pendingInvokeParams]). One body for [enterInitialConfiguration] and
     * [enterAt].
     */
    private fun declareDatamodelOfStart() {
        try {
            declareDatamodel()
        } finally {
            pendingInvokeParams = emptyMap()
        }
    }

    /**
     * Start the event processing loop.
     *
     * W3C SCXML Appendix D: Enter initial state, then process events.
     *
     * A machine with a script engine establishes its script session first, on
     * the caller's thread, before the coroutine of the run is launched; one
     * whose session cannot be established is not started (docs/adr/0096): no
     * coroutine is launched, no state is entered, no executable content runs,
     * no event is taken, and the inbox is not opened. A machine without a
     * script engine has no session to fail.
     *
     * @param scope CoroutineScope that controls the lifecycle.
     *              Use `viewModelScope` for Android, `TestScope` for testing.
     * @throws ScriptSessionUnavailableException naming the step that failed,
     *   when the script session cannot be established.
     */
    fun start(scope: CoroutineScope) {
        if (job != null) return  // Already started

        // Appendix D's `interpret` creates the datamodel before the initial
        // configuration is entered. Its session is established here rather than
        // inside the coroutine below, so a refusal reaches the caller of `start`
        // instead of ending a coroutine it holds no handle on, and nothing of
        // the run has begun when it does (docs/adr/0096).
        establishScriptSessionForStart()?.let { throw ScriptSessionUnavailableException(it) }

        // A run that follows a stop, or one that ended, gets an open inbox; what
        // was posted before this first run is kept for it.
        openInbox()

        // R2 fix: Store scope for delayed send support
        engineScope = scope

        // The loop owns the engine from here: every stretch of it holds
        // [macrostepLock], which is what an owner-thread operation checks.
        confinement = Confinement.OwnLoop

        beginRun()
        job = scope.launch(Dispatchers.Default) {
            val running = coroutineContext
            // The entry is one stretch of the loop between two suspensions, held
            // under [macrostepLock] as every other is. Whether the loop goes on
            // is read inside it, where [stop] cannot be changing what it reads.
            val loops = underMacrostepLock(running) {
                // Entering the initial configuration is one turn, as it is in the
                // synchronous mode ([initialize]): one reading, and one sample of it.
                val opened = beginTurn()
                try {
                    // R4 fix: Execute initial entry on Dispatchers.Default, not caller thread
                    enterInitialConfiguration()
                    settleCurrentState()

                    // Flush pending final state from initial entry (e.g., test415:
                    // initial state IS a final state)
                    flushPendingFinalState()

                    // §scxml-D-mainEventLoop: the first macrostep completes as every
                    // later one does — the eventless transitions and the internal
                    // events the initial entry raised (done.state from a <final>),
                    // the invokes it armed, and back to the drain for what those
                    // invokes raised ([completeMacrostep]).
                    completeMacrostep()
                    macrostepSettled()

                    // §scxml-3.7: Only enter event loop if not already in final state
                    // (child SMs may reach final state during drainEventlessAndInternal)
                    !isInFinalState
                } finally {
                    endTurn(opened)
                }
            }
            while (loops) {
                val queued = awaitNextExternalEvent() ?: break
                val goOn = underMacrostepLock(running) {
                    if (isInFinalState) {
                        // The run ended after the wait took [queued]: it is never
                        // looked at, and is counted as what the queue held then was.
                        noteUnseenEvent(queued.event)
                        false
                    } else {
                        // §scxml-6.4: the refusal of a stale ending, the door and
                        // the preliminary acts are the synchronous loop's own step
                        // ([processNextExternalEvent]), and the macrostep is
                        // completed after it whatever it took, as that loop does.
                        // The macrostep is one turn, as [tick]'s are.
                        val opened = beginTurn()
                        try {
                            processNextExternalEvent(queued)
                            finishMacrostep()
                        } finally {
                            endTurn(opened)
                        }
                        true
                    }
                }
                if (!goOn) break
            }

            // §scxml-6.2: a terminated session must not deliver the delayed
            // events it still had waiting (test187). What performs them is the
            // loop that has just ended, so none is delivered; [stop] discards them.
        }
    }

    // --- Sync Execution API (C++ AOT StaticExecutionEngine pattern) ---

    /**
     * §scxml-3.2 / §scxml-3.3: Synchronous initialization (C++ initialize() pattern).
     *
     * Enters initial configuration, runs macrostep completion loop until stable.
     * No coroutines — completes immediately for simple state machines.
     * For delayed sends/invokes, follow with [tick] polling loop.
     *
     * A machine with a script engine establishes its script session first, and
     * one whose session cannot be established is not started (docs/adr/0096):
     * no state is entered, no executable content runs, no event is taken, the
     * inbox is not opened and the run is not owned by this thread. A machine
     * without a script engine has no session to fail, and never throws it.
     *
     * @throws ScriptSessionUnavailableException naming the step that failed,
     *   when the script session cannot be established.
     */
    fun initialize() {
        // Appendix D's `interpret` creates the datamodel before the initial
        // configuration is entered, so its session is established before
        // anything of the run begins, and a session that cannot be established
        // refuses the start here (docs/adr/0096).
        establishScriptSessionForStart()?.let { throw ScriptSessionUnavailableException(it) }

        syncMode = true
        // The thread that starts a synchronous run is its owner (ARCHITECTURE.md
        // "Engine Threading"), and the run takes what was posted before it.
        ownByThisThread()
        openInbox()
        // §scxml-3.13: entering the initial configuration is one turn, and the
        // `<onentry>` handlers it runs arm their `<send delay>`s against one
        // instant — see [beginTurn] for what reading the clock per `<send>`
        // did to two of them.
        val opened = beginTurn()
        try {
            beginRun()
            enterInitialConfiguration()
            settleCurrentState()
            flushPendingFinalState()

            // §scxml-D-mainEventLoop: hand over to the outer loop. The macrostep
            // completes on eventless transitions and internal events, then the
            // invokes for the states just entered run, and only then is anything
            // taken off the external queue — so an autoforward child is live for
            // every event onentry queued on the way in.
            runMainEventLoop()
        } finally {
            endTurn(opened)
        }
    }

    /**
     * §scxml-3.2: enter a configuration this document already describes,
     * without re-running the `onEntry` actions an earlier run already ran.
     *
     * ## What it is for
     *
     * A host that persisted where a machine was and is bringing it back in a
     * new process. [initialize] replays the document from its initial state,
     * which runs every `onEntry` on the way in — a resumed session would send
     * its greeting twice, re-arm timers, and re-issue acts whose recipients
     * already received them.
     *
     * ## What it takes, and why two arguments
     *
     * Exactly what the two readers on this engine publish:
     * [activeConfiguration] and [currentState]. Handing back both is not
     * redundancy — for a machine with `<parallel>` states the configuration
     * does not determine the current state. The current state is the leaf the
     * engine descended to, so which region it sits in is a fact about the
     * transition history rather than about the configuration, and a set alone
     * cannot recover it. This engine STORES the leaf it is given, so a host
     * that journalled [currentState] gets that same leaf back rather than
     * whichever one document order happens to end on.
     *
     * ## What it refuses
     *
     * Every set that is not a configuration of THIS document — see
     * [validateConfiguration] for the rules and [ConfigurationRejection] for
     * what each refusal names. Validation runs before any mutation, so a
     * refused call leaves the engine exactly as it was; entering "near" the
     * requested configuration is the one outcome this door must never produce,
     * because a host has no way to detect it afterwards.
     *
     * It also refuses a machine whose script session cannot be established,
     * with [ConfigurationRejection.SCRIPT_SESSION_UNAVAILABLE] and the
     * [ScriptSessionFailure] naming the step that failed (docs/adr/0096): the
     * session is established before any of the rest is touched, so nothing is
     * entered and the inbox is not opened. What such a refusal does touch is a
     * session an earlier run of this engine left readable, which every start
     * releases before it makes its own.
     *
     * ## What it does not do
     *
     *  - No `onEntry`, and no `onExit`: no state is entered or left.
     *  - No macrostep. [initialize] settles the machine before returning; this
     *    does not, because the configuration handed in was already a settled
     *    one — running the loop here could take an eventless transition the
     *    earlier run had no reason to take, and fire the sends on the way. The
     *    host drives on with [processEventSync] or [tick] as it otherwise
     *    would.
     *  - No datamodel restore. §scxml-5.3 declaration still runs through
     *    [declareDatamodel], so the variables exist with their document
     *    defaults and a host can then put its saved values back through the
     *    script engine — the engine does not persist datamodel state and does
     *    not pretend to.
     *
     * The Kotlin twin of `Engine::enter_at` (Rust), `enterAt` (C++), `EnterAt`
     * (Go) and `enter_at` (Python).
     *
     * @return a verdict whose [ConfigurationVerdict.rejection] is
     *         [ConfigurationRejection.NONE] on success; the rule that was
     *         broken otherwise, or the failure of the script session, with the
     *         configuration and the inbox untouched.
     */
    fun enterAt(configuration: Collection<S>, current: S): ConfigurationVerdict {
        // Before anything is touched: a rejection must not half-enter.
        val verdict = judgeConfiguration(configuration, current)
        if (verdict != ConfigurationRejection.NONE) {
            return ConfigurationVerdict(verdict)
        }

        // §scxml-5.3: the datamodel is declared before anything can read it, in
        // a session established first; a session that cannot be established
        // refuses the entry before the configuration or the inbox is touched,
        // as a configuration of another document is (docs/adr/0096).
        establishScriptSessionForStart()?.let {
            return ConfigurationVerdict(ConfigurationRejection.SCRIPT_SESSION_UNAVAILABLE, it)
        }

        // The synchronous door, like [initialize] — a host that resumes drives
        // the machine on with [processEventSync] / [tick], and both read this.
        syncMode = true
        // The thread that resumes the machine is its owner from here, as the one
        // that initializes it is.
        ownByThisThread()
        openInbox()

        // §scxml-5.3: the datamodel is declared before anything can read it.
        // This is not a state entry action — `<datamodel>` holds `<data>`, not
        // executable content — so it runs here for the same reason it runs on
        // the way into [initialize].
        declareDatamodelOfStart()

        this.configuration.clear()
        this.configuration.addAll(configuration)
        // The restored states were entered by the run being resumed, so their
        // late-bound <data> is that run's — the host restores it, and a later
        // re-entry must not bind it again (§scxml-D-enterStates isFirstEntry).
        lateBoundStates.clear()
        lateBoundStates.addAll(configuration)
        _currentState.value = current
        // A configuration restored AT a top-level <final> is a run that has
        // already ended there; any other is still running.
        val endedHere = isFinalState(current) && parentOf(current) == null
        terminalState = if (endedHere) current else null
        isInFinalState = endedHere
        // A run that has ended takes no input, as one that ends here does, and
        // what was posted before is applied as it would be to that run.
        if (endedHere) closeInbox()

        return ConfigurationVerdict.ACCEPTED
    }

    /** Whether [configuration] is one of this document, with [current] as its current state. */
    private fun judgeConfiguration(configuration: Collection<S>, current: S): ConfigurationRejection =
        validateConfiguration(
            configuration.toList(),
            current,
            ::parentOf,
            { !isCompoundState(it) && !isParallelState(it) },
            ::isParallelState,
            ::childStatesOf,
        )

    // ── SCE Accepted Subset §2.15: saving a sce-static machine, restoring it ──
    //
    // The steps every generated `save`/`restore` takes alike; the generated
    // machine adds only its own variables between them. The Kotlin twin of
    // `sce_rust_runtime::saved_state::{save, upgrade, enter}`.

    /**
     * This machine's [SavedState], with the [variables] its generated code
     * read from its fields. The configuration is written in document order,
     * so the same machine saves the same text on every backend, and every
     * waiting delayed `<send>` is written as the moment it comes due on the
     * wall clock whose reading now is [wallNowMs] ([SavedState]).
     *
     * A machine any of whose record schemas is past its first revision names
     * each such revision in `revisions` and writes the revised shape of
     * [shape]; any other writes the first shape and no `revisions`, the text it
     * wrote before schemas had revisions (docs/adr/0044).
     *
     * Refused for a machine that is not running — never started, or ended at
     * a top-level `<final>`, where there is nothing left to resume — and for
     * one whose last macrostep stopped at the microstep ceiling: its
     * configuration is not a settled one, and a restore would resume it as if
     * it were. Refused, too, for a state whose text would nest deeper than a
     * restore reads one ([Json.MAX_DEPTH]), as a tree of children running one
     * inside another comes to nest: it is refused here, while the machine runs,
     * and not where its process is gone.
     */
    protected fun savedState(shape: SavedShape, variables: Map<String, Any?>, wallNowMs: Long): SavedState {
        if (configuration.isEmpty() || isInFinalState) {
            throw StateRefusal("the machine is not running: it was never started, or it has ended")
        }
        // A machine driven by its own coroutine ([start]) runs its macrosteps
        // on another thread while the host would be reading it here, and its
        // queued events sit in a channel nothing can read without taking them.
        // Whether a save caught it between two macrosteps would depend on
        // timing, so it is refused for the mode, which a host chooses once per
        // run, rather than for the moment.
        if (!syncMode) {
            throw StateRefusal(
                "the machine is driven by its own coroutine (start); a saved state is taken from " +
                    "a machine the host drives (initialize, then processEventSync or tick)")
        }
        if (macrostepTruncated) {
            throw StateRefusal(
                "the machine's last macrostep stopped at the microstep ceiling, so it does not " +
                    "stand at a settled configuration")
        }
        // Read before anything is built, so a delayed send this state cannot
        // carry refuses the save instead of being left out of it.
        val pending = pendingSends(wallNowMs)
        // The revision of each record schema and each enum past its first, whose
        // digest list is empty exactly when it is in its first revision: the
        // record schemas first, then the enums, each in the order the generator
        // gave them, so the same machine writes the same text on every backend.
        val revisions = LinkedHashMap<String, SavedRevision>()
        for (record in shape.records) {
            val fields = record.revisions.lastOrNull() ?: continue
            revisions[record.event] = SavedRevision(record.revision, fields)
        }
        for (lineage in shape.enums) {
            val fields = lineage.revisions.lastOrNull() ?: continue
            revisions[lineage.key] = SavedRevision(lineage.revision, fields)
        }
        // A tree of sessions names its session, and a session id is never empty
        // (docs/adr/0045): a machine built by hand that was never given one has
        // none to save.
        val session = sessionIdentity
        if (session.isEmpty()) {
            throw StateRefusal("the machine has no session id, which a saved state names it by")
        }
        // Each running child with its whole state, judged against the session
        // it is saved in: a refusal inside one names it by its path.
        val children = savedChildren(wallNowMs)
        return SavedState(
            // The format-2 shape, which format 3 names as it is: an enum is named
            // by its document, and the origin pair changes no document.
            shape = if (revisions.isEmpty()) shape.format2First else shape.format2Revised,
            revisions = revisions,
            // The configuration this machine was generated for, none for a
            // machine of no product line (docs/adr/0057 §7).
            features = shape.features,
            sessionId = session,
            // docs/adr/0150, D6: the root's, which the text writes once, at the root.
            incarnation = incarnation,
            invokeStarts = staticInvokes.mapNotNull { (id, _) -> invokeStarts[id]?.let { id to it } }
                .toMap(LinkedHashMap()),
            configuration = configuration.sortedBy(::documentOrderOf).map(::stateIdOf),
            current = stateIdOf(_currentState.value),
            variables = variables,
            // State ids in document order, keyed by the history's id and ordered
            // by it: the text one machine writes is every backend's.
            history = historyValues.entries
                .map { (history, states) ->
                    historyIdOf(history) to states.sortedBy(::documentOrderOf).map(::stateIdOf)
                }
                .sortedWith { a, b -> Json.compareKeys(a.first, b.first) }
                .toMap(LinkedHashMap()),
            pending = pending,
            invokes = SavedInvokes.Resumed(children),
            hostInvokes = runningHostInvokes(wallNowMs),
            // docs/adr/0107, D4: by the id's bytes, the order every backend writes.
            hostInvokeStarts = hostInvokeStarts.entries
                .sortedWith { a, b -> Json.compareKeys(a.key, b.key) }
                .associateTo(LinkedHashMap()) { it.key to it.value },
            hostInvokeToken = nextHostInvokeToken,
            autoSendSeq = autoSendSeq,
            external = externalEventQueue.map { queued ->
                SavedEvent(
                    // §scxml-5.10: saved under the name the event ARRIVED under, so a
                    // restore gives the machine the same `_event.name`.
                    name = queued.metadata.name.ifEmpty {
                        eventNameOf(queued.event)
                            ?: error("a queued event the document does not name: ${queued.event}")
                    },
                    data = queued.metadata.data,
                    type = queued.metadata.type,
                    sendId = queued.metadata.sendId,
                    // docs/adr/0090, section 7: the pair the delivering processor
                    // wrote, and the sending session it named, if any.
                    origin = queued.metadata.origin,
                    sender = queued.metadata.sender,
                    invokeId = queued.metadata.invokeId,
                    hostInvokeToken = queued.metadata.hostInvokeToken,
                )
            },
        ).wouldBeRead()
    }

    /**
     * Every host-run invocation that is running, or was re-armed by a restore
     * and has yet to start, as a saved state holds it: the request it was
     * started with and the wall-clock moment its deadline comes due, [wallNowMs]
     * plus the time left on this machine's [clock]. Ordered by `(type, id)`, so
     * every backend writes them in the same order.
     */
    private fun runningHostInvokes(wallNowMs: Long): List<SavedHostInvoke> {
        val now = engineElapsedUs()
        fun dueOf(atUs: Long): Long = saturatingAdd(wallNowMs, usToMsCeil((atUs - now).coerceAtLeast(0L)))
        val running = startedHostInvokes.values.map { started ->
            val deadlineAt = scheduledSends
                .firstOrNull { it.hostInvokeDeadline?.token == started.token }
                ?.fireTimeUs
            started.request to deadlineAt
        } + restoredHostInvokes.map { restored ->
            restored.request to when (val deadline = restored.deadline) {
                RestoredDeadline.None -> null
                is RestoredDeadline.At -> deadline.atUs
                RestoredDeadline.Passed -> now
            }
        }
        return running
            // By type and then id, each by its code points (docs/adr/0151, D2): the
            // order every backend writes them in, which `String.compareTo` is not.
            .sortedWith { a, b ->
                Json.compareKeys(a.first.processorType, b.first.processorType).takeIf { it != 0 }
                    ?: Json.compareKeys(a.first.invokeId, b.first.invokeId)
            }
            .map { (request, deadlineAt) ->
                SavedHostInvoke(
                    processorType = request.processorType,
                    invokeId = request.invokeId,
                    start = request.start,
                    src = request.src,
                    params = request.params,
                    data = request.eventData,
                    content = request.content,
                    due = deadlineAt?.let(::dueOf),
                )
            }
    }

    /**
     * Every delayed send still waiting, as a saved state holds it: written as
     * the wall-clock moment it comes due — [wallNowMs] plus the time left on
     * this machine's [clock], rounded up to a whole millisecond, none for one
     * already past — in the order the machine would deliver them
     * ([scheduledSends] is kept in that order).
     *
     * A send the format cannot carry — one routed to a parent or a child
     * session, or an invocation's deadline — refuses the save. A document that
     * makes one is generated without the save API, so no generated machine
     * reaches this; the refusal is for a machine built by hand, where leaving
     * the entry out would restore a machine that never delivers it and say
     * nothing.
     */
    private fun pendingSends(wallNowMs: Long): List<SavedSend> {
        val now = engineElapsedUs()
        return scheduledSends.mapNotNull { entry ->
            val due = saturatingAdd(wallNowMs, usToMsCeil((entry.fireTimeUs - now).coerceAtLeast(0L)))
            val hostSend = entry.hostSend
            val route = entry.route
            val deadline = entry.hostInvokeDeadline
            val act = when {
                // The deadline of a running host-run invocation is not a send:
                // it is saved with the invocation, as its `due`
                // ([runningHostInvokes]), and left out here. One that belongs to
                // no running invocation is refused like a send the format cannot
                // carry.
                deadline != null ->
                    if (startedHostInvokes[deadline.processorType to deadline.invokeId]?.token == deadline.token) {
                        return@mapNotNull null
                    } else {
                        throw StateRefusal(
                            "the deadline of the invocation '${deadline.invokeId}' belongs to no " +
                                "invocation this machine is running")
                    }
                // The request's value is not saved: a send that carries one has
                // no delay, so it is never pending here.
                hostSend != null -> SavedAct.Host(
                    processorType = hostSend.processorType,
                    event = hostSend.eventName,
                    target = hostSend.target,
                    content = hostSend.content,
                    params = hostSend.params,
                    sendId = hostSend.sendId,
                    data = hostSend.eventData,
                    invokeId = hostSend.invokeId,
                )
                // docs/adr/0090, section 7: a send to this session's external
                // queue, to its parent or to a child is this session's own, which
                // the SCXML processor delivers, so it names this session as its
                // sender. One to its internal queue delivers an internal event,
                // which has no origin and no sender, so it names neither.
                route == null -> SavedAct.Raise(
                    event = pendingEventName(entry),
                    data = entry.metadata.data,
                    sendId = entry.sendId,
                    sender = sessionIdentity,
                )
                route == ScheduledRoute.InternalQueue -> SavedAct.Internal(
                    event = pendingEventName(entry),
                    data = entry.metadata.data,
                    sendId = entry.sendId,
                )
                // The session that started this one, and a running child of it: both
                // are sessions the tree holds (docs/adr/0045).
                route is ScheduledRoute.Parent -> SavedAct.Parent(
                    event = route.eventName,
                    data = route.eventData,
                    sendId = entry.sendId,
                    sender = sessionIdentity,
                )
                route is ScheduledRoute.Invocation -> SavedAct.Child(
                    invokeId = route.invokeId,
                    event = route.eventName,
                    data = route.eventData,
                    sendId = entry.sendId,
                    sender = sessionIdentity,
                )
                else -> throw StateRefusal(
                    "the delayed send '${entry.sendId}' is routed to $route, a session a saved " +
                        "state does not carry")
            }
            SavedSend(due, act)
        }
    }

    /** The document's name for the event a waiting entry delivers. */
    private fun pendingEventName(entry: ScheduledSendEntry): String {
        // Justification (UNCHECKED_CAST): an entry that delivers an event of
        // this machine's own was queued by [scheduleSend] or
        // [scheduleInternalSend], which accept only E.
        @Suppress("UNCHECKED_CAST")
        val event = entry.event as E
        return eventNameOf(event) ?: error("a waiting send of an event the document does not name: $event")
    }

    /**
     * [saved] as a state of this machine, or a refusal: unless it has not
     * started — a restore stands in place of [initialize] — [saved] is a state
     * of this [shape] ([SavedState.upgrade], which also gives each record saved
     * at an earlier revision of its schema the defaults of the fields added
     * since), and the configuration it names is one of this document. Judged
     * before any variable is written, so a refused restore leaves the machine as
     * it was. The generated restore reads its variables from what this returns.
     */
    protected fun beginRestore(saved: SavedState, shape: SavedShape): SavedState {
        if (configuration.isNotEmpty() || isInFinalState) {
            throw StateRefusal("a machine is restored in place of initialize, and this one has already started")
        }
        val grown = SavedState.upgrade(saved, shape)
        judgeSessionId(grown)
        val (states, current) = savedConfiguration(grown)
        val verdict = judgeConfiguration(states, current)
        if (verdict != ConfigurationRejection.NONE) {
            throw StateRefusal("the saved configuration is refused: ${verdict.reason}")
        }
        savedHistory(grown)
        savedPending(grown)
        savedInvokes(grown, states)
        judgeChildren(grown)
        savedHostInvokes(grown, states)
        savedExternal(grown)
        return grown
    }

    /**
     * Refuse [saved] when it names a session id this machine cannot carry on
     * under: a session a parent started has the id its parent derives for it
     * (`<parent>.<invokeid>`), and every id the tree holds names sessions by it,
     * so a child saved under another is not one this tree holds (docs/adr/0045).
     * A root binds the saved id in place of the one it was given or drew, and has
     * nothing to refuse.
     */
    private fun judgeSessionId(saved: SavedState) {
        val bound = saved.boundSessionId ?: return
        val derived = assignedSessionId ?: return
        if (bound != derived) {
            throw StateRefusal(
                "the saved session is named '$bound', and the session this parent starts here is named '$derived'")
        }
    }

    /**
     * The machine to resume [child], a running child a tree of sessions lists, as
     * the `<invoke>` that started it builds it, with what a start would do with
     * the child once it is built: whether it takes the parent's events on, the
     * event its ending raises, its `<finalize>`. Overridden by generated code
     * when the document saves; refuses a child the document does not start.
     */
    protected open fun buildSavedChild(child: SavedChild): ResumedChild<E> =
        throw StateRefusal("the document starts no child session, so '${child.id}' cannot be one it was running")

    /** A child machine a restore builds, and how its start is wired ([buildSavedChild]). */
    protected class ResumedChild<E>(
        val engine: StateMachineEngine<*, *>,
        val autoforward: Boolean,
        val doneEvent: E?,
        val finalizeScript: String,
        /**
         * What the factory of children's routers is asked with for this child, as a
         * start asks it (`startInvoke`'s `childDocument`): the stem of the child's
         * document, empty for one written inline.
         */
        val meshDocument: String = "",
        /**
         * What `_event.invokeid` is for an event the child sends its parent, as a
         * start passes it (`startInvoke`'s `eventInvokeId`): the document's own id,
         * or `null` for an invoke that keeps the id it was started under in an
         * `idlocation`, which the saved child carries.
         */
        val eventInvokeId: String? = null,
    )

    /**
     * Judge everything of [saved]'s running children before anything is built
     * (docs/adr/0045, section 3, step 1): each `start` is the count its `<invoke>`
     * holds, each `document` is one the `<invoke>` can start, and each session is
     * of that document's shape, down to the last grandchild. A refusal names the
     * child by its path and builds nothing.
     */
    private fun judgeChildren(saved: SavedState) {
        val resumed = saved.invokes as? SavedInvokes.Resumed ?: return
        // A restore of this machine that has already judged these children (the
        // judgement of a child session is its own restore's, made by its parent
        // before it resumes it) built them once, and builds them no more: building
        // one asks the host for the child's host, and a refused or repeated
        // judgement must not have asked it twice.
        if (judgedChildren?.first === resumed) return
        judgedChildren = null
        val built = ArrayList<ResumedChild<E>>()
        // A count of starts names an `<invoke>` of the document.
        for ((id, _) in saved.invokeStarts) {
            if (staticInvokes.none { it.first == id }) {
                throw StateRefusal("invokestarts counts '$id', which the document does not invoke")
            }
        }
        resumed.children.forEachIndexed { i, child ->
            val counted = saved.invokeStart(child.id)
            if (child.start != counted) {
                throw StateRefusal(
                    "invokes[$i] is start ${child.start} of '${child.id}', and the session counts $counted " +
                        "starts of it: a state re-entered cancels the earlier child before it starts the next one")
            }
            // The id the child would be given where it is built, derived from the
            // parent's own, which this restore is about to bind.
            val derived = "${saved.sessionId}.${child.invokeId}"
            if (child.session.sessionId != derived) {
                throw StateRefusal(
                    "invokes[$i].session's id is '${child.session.sessionId}', and a child of " +
                        "'${saved.sessionId}' started under '${child.invokeId}' is '$derived'")
            }
            // docs/adr/0150, D6: a child is of its root's incarnation, and the text
            // holds it once, so a tree whose child holds another could not be written.
            if (child.session.incarnation != saved.incarnation) {
                throw StateRefusal(
                    "invokes[$i].session holds another incarnation than the session that started it, " +
                        "and every session of a tree holds its root's")
            }
            val resumedChild = try {
                buildSavedChild(child)
            } catch (refusal: StateRefusal) {
                throw StateRefusal("invokes[$i]: ${refusal.message}")
            }
            resumedChild.engine.assignedSessionId = derived
            resumedChild.engine.assignedIncarnation = saved.incarnation
            try {
                resumedChild.engine.judgeAsSession(child.session)
            } catch (refusal: StateRefusal) {
                throw refusal.within("invokes[$i].session")
            }
            built.add(resumedChild)
        }
        // Held for the resume that follows, which resumes these very machines: a
        // judgement that refused holds nothing.
        judgedChildren = resumed to built
    }

    /** The children [judgeChildren] built and judged, for [resumeChildren] to resume in their place. */
    private var judgedChildren: Pair<SavedInvokes.Resumed, List<ResumedChild<E>>>? = null

    /**
     * Refuse [saved] unless this machine, fresh as a child is built, could be
     * restored from it, changing nothing. Overridden by generated code when the
     * document saves.
     */
    protected open fun judgeAsSession(saved: SavedState): Unit =
        throw StateRefusal("this machine has no saved state, so a session it runs cannot be restored")

    /**
     * docs/adr/0045: restore this machine from [saved], the state of a child
     * session, in place of [initialize]. Overridden by generated code when the
     * document saves.
     */
    protected open fun restoreAsSession(saved: SavedState, wallNowMs: Long): Unit =
        throw StateRefusal("this machine has no saved state, so a session it runs cannot be restored")

    /**
     * §scxml-6.4.1: the `<invoke>`s of this document a declared host invoker
     * runs, each as `(type, id)` with the state that holds it — what a restore
     * judges the host-run invocations a saved state lists against. Overridden by
     * generated code when the document saves.
     */
    protected open val staticHostInvokes: List<Triple<String, String, S>> get() = emptyList()

    /**
     * The host-run invocations [saved] lists, or the refusal that says which one
     * this document could not have been running: one it does not hand to a host
     * (by the `(type, id)` it declares), one whose state the saved configuration
     * does not stand in, or one named twice.
     */
    private fun savedHostInvokes(saved: SavedState, configuration: List<S>): List<SavedHostInvoke> {
        val seen = HashSet<Pair<String, String>>()
        saved.hostInvokes.forEachIndexed { i, host ->
            val owner = staticHostInvokes
                .firstOrNull { it.first == host.processorType && it.second == host.invokeId }?.third
                ?: throw StateRefusal(
                    "hostinvokes[$i] is '${host.invokeId}' of type '${host.processorType}', which the " +
                        "document does not have a host invoker run")
            if (owner !in configuration) {
                throw StateRefusal(
                    "hostinvokes[$i] is '${host.invokeId}', whose state the saved configuration does not " +
                        "stand in")
            }
            if (!seen.add(host.processorType to host.invokeId)) {
                throw StateRefusal("hostinvokes[$i] is '${host.invokeId}', which an earlier entry already names")
            }
            // docs/adr/0107, D4: a running invocation is the latest start of its
            // `<invoke>`, since a state re-entered cancels the earlier one first.
            val count = saved.hostInvokeStarts[host.invokeId] ?: 0L
            if (host.start != count) {
                throw StateRefusal(
                    "hostinvokes[$i] is start ${host.start} of '${host.invokeId}', and the session counts " +
                        "$count starts of it: a state re-entered cancels the earlier start before it makes " +
                        "the next one")
            }
        }
        // A count of host-run starts names an `<invoke>` the document hands a host.
        for (id in saved.hostInvokeStarts.keys) {
            if (staticHostInvokes.none { it.second == id }) {
                throw StateRefusal(
                    "hostinvokestarts counts '$id', which the document does not have a host invoker run")
            }
        }
        return saved.hostInvokes
    }

    /**
     * Re-arm each host-run invocation [saved] lists, in the order it lists them.
     * None starts here: each starts at the top of the first macrostep the host
     * drives ([startRestoredHostInvokes]). A deadline comes due
     * `due - wallNowMs` after now on this machine's own clock; one already due
     * ends the invocation without a start.
     */
    private fun rearmHostInvokes(saved: SavedState, wallNowMs: Long) {
        val now = engineElapsedUs()
        for (host in saved.hostInvokes) {
            val due = host.due
            val deadline = when {
                due == null -> RestoredDeadline.None
                due <= wallNowMs -> RestoredDeadline.Passed
                else -> RestoredDeadline.At(saturatingAdd(now, msToUs(due - wallNowMs)))
            }
            restoredHostInvokes.add(
                RestoredHostInvoke(
                    HostInvokeRequest(
                        processorType = host.processorType,
                        invokeId = host.invokeId,
                        src = host.src,
                        params = host.params,
                        eventData = host.data,
                        content = host.content,
                        restarted = true,
                        // docs/adr/0107, D4: the start it repeats, not a new one.
                        start = host.start,
                    ),
                    deadline,
                )
            )
        }
    }

    /**
     * §scxml-6.4: the `<invoke type="scxml">`s of this document, each with the
     * state that holds it, in document order — what a restore judges the
     * invocations a saved state lists against. Overridden by generated code
     * when the document saves.
     */
    protected open val staticInvokes: List<Pair<String, S>> get() = emptyList()

    /**
     * §scxml-6.4: defer the start of the `<invoke>` [invokeId] held by [state],
     * as entering [state] defers it; the macrostep's end then starts its child.
     * A restore calls this for each running invocation a saved state lists. The
     * child is not saved, so what it needs is exactly what entering the state
     * does. Overridden by generated code when the document saves.
     */
    protected open fun restartInvoke(invokeId: String, state: S) {}

    /**
     * Every `<invoke>` of this document whose child session is running, in
     * document order, each with the child's whole state (docs/adr/0045). A
     * child that has ended is not running, though its entry may stay until the
     * macrostep's cleanup: its `done.invoke` is in the external queue or already
     * taken, and a restore must not bring it back. A refusal inside a child's own
     * state names it by its path from this session.
     */
    private fun savedChildren(wallNowMs: Long): List<SavedChild> {
        val children = ArrayList<SavedChild>()
        for ((id, _) in staticInvokes) {
            val entry = activeInvokes[id] ?: continue
            if (entry.child.isInFinalState) continue
            val index = children.size
            val session = try {
                entry.child.saveAsSession(wallNowMs)
            } catch (refusal: StateRefusal) {
                throw refusal.within("invokes[$index].session")
            }
            children.add(
                SavedChild(
                    id = id,
                    start = invokeStarts[id] ?: error("the running child of '$id' was never counted as a start"),
                    invokeId = entry.generatedInvokeId,
                    document = entry.document,
                    session = session,
                )
            )
        }
        return children
    }

    /**
     * docs/adr/0045: this machine's whole state as a child session of another's
     * saved state. Overridden by generated code when the document saves; a machine
     * that does not refuses, naming it.
     */
    protected open fun saveAsSession(wallNowMs: Long): SavedState =
        throw StateRefusal("this machine has no saved state, so a session it runs cannot be saved")

    /**
     * The running invocations [saved] lists, each with the state that holds it,
     * or the refusal that says which one this document cannot restart: one it
     * does not invoke, one whose state the saved configuration does not stand
     * in, or one named twice — each would start a child the saved machine could
     * not have had.
     */
    private fun savedInvokes(saved: SavedState, configuration: List<S>): List<Pair<String, S>> {
        val seen = HashSet<String>()
        return saved.invokeIds.mapIndexed { i, id ->
            val owner = staticInvokes.firstOrNull { it.first == id }?.second
                ?: throw StateRefusal("invokes[$i] is '$id', which the document does not invoke")
            if (owner !in configuration) {
                throw StateRefusal(
                    "invokes[$i] is '$id', whose state the saved configuration does not stand in")
            }
            if (!seen.add(id)) {
                throw StateRefusal("invokes[$i] is '$id', which an earlier entry already names")
            }
            id to owner
        }
    }

    /**
     * Stand this machine, whose variables already hold what [saved] holds, at
     * the configuration [saved] names ([enterAt]), which [beginRestore]
     * judged: no `<onentry>` runs and no `<data>` is evaluated, since the
     * saved run already did both. The snapshot is published, as a completed
     * macrostep would.
     *
     * The delayed sends [saved] holds are armed against this machine's
     * [clock], which has to be installed before the restore as it has before
     * [initialize]: each comes due `due - wallNowMs` after now, [wallNowMs]
     * being what time it is on the wall clock the saved `due`s were written
     * against, and one already due comes due now, behind the ones due before
     * it ([SavedState]).
     */
    protected fun enterSaved(saved: SavedState, wallNowMs: Long) {
        val (states, current) = savedConfiguration(saved)
        // A saved machine is a `sce-static` one (SCE Accepted Subset §2.15),
        // which has no script session to fail, so a refusal here is the one
        // [beginRestore] judged against.
        val entered = enterAt(states, current)
        check(entered.accepted) {
            "beginRestore judged this configuration and enterAt refused it: ${entered.reason}"
        }
        // What each `<history>` recorded, which the saved run's exits wrote and
        // this one has not made.
        historyValues.putAll(savedHistory(saved))
        // Armed in the order they were saved, which is the order they are
        // delivered in: entries due at the same moment keep it, since the
        // sequence number is the tie-break.
        val now = engineElapsedUs()
        for ((due, armed) in savedPending(saved)) {
            scheduledSends.add(
                armed.copy(
                    fireTimeUs = saturatingAdd(now, msToUs((due - wallNowMs).coerceAtLeast(0L))),
                    sequenceNum = schedulerSequence++,
                )
            )
        }
        scheduledSends.sortWith(compareBy<ScheduledSendEntry> { it.fireTimeUs }.thenBy { it.sequenceNum })
        // Behind nothing, in the order they were saved: enterAt left the
        // machine in the host-driven mode, whose queue this is.
        externalEventQueue.addAll(savedExternal(saved))
        rearmHostInvokes(saved, wallNowMs)
        hostInvokeStarts.clear()
        hostInvokeStarts.putAll(saved.hostInvokeStarts)
        nextHostInvokeToken = saved.hostInvokeToken
        autoSendSeq = saved.autoSendSeq
        // The session carries on under the id it had, which every child's id and a
        // peer's address name, and numbers a start after the restore on from the
        // count it had reached.
        // Its root's incarnation with it, none for a tree saved before format 5
        // (docs/adr/0150, D6); a format-1 state holds neither, and the machine
        // keeps the identity it was created with.
        if (assignedSessionId == null && bindsRootSessionId) {
            saved.boundSessionId?.let { bound ->
                rootSessionId = bound
                rootIncarnation = saved.incarnation
                rootIncarnationSettled = true
            }
        }
        invokeStarts.putAll(saved.invokeStarts)
        when (val invokes = saved.invokes) {
            // Format 2: each running child was saved whole, and carries on where it
            // stood; nothing starts and nothing is sent (docs/adr/0045).
            is SavedInvokes.Resumed -> resumeChildren(invokes, wallNowMs)
            // Format 1 holds a child by its id alone, so each is started again from
            // its beginning, the one case in which a child restarts. Last, so what a
            // child sends as it starts stands behind what was already waiting: the
            // saved machine's queue was ahead of it. Started as entering the state
            // starts them — deferred, then run together — so a child that ends as it
            // starts raises `done.invoke` the way it would have.
            is SavedInvokes.Restarted -> {
                for ((id, owner) in savedInvokes(saved, states)) restartInvoke(id, owner)
                startDeferredInvokes()
            }
        }
        onMacrostepComplete(false)
    }

    /**
     * docs/adr/0045, section 3, step 3: resume each of [children] in the order
     * given, each built as starting it builds it and restored where it stood in
     * place of initialized — no `<onentry>`, no `<data>`, no `<param>` or namelist
     * evaluated, no `idlocation` written, nothing sent. [beginRestore] judged all
     * of it, so none refuses here.
     */
    private fun resumeChildren(resumed: SavedInvokes.Resumed, wallNowMs: Long) {
        val judged = judgedChildren?.takeIf { it.first === resumed }?.second
            ?: error("beginRestore judges every child before any is resumed (codegen invariant)")
        judgedChildren = null
        resumed.children.forEachIndexed { i, child ->
            val built = judged[i]
            val engine = adoptChild(built.engine, child.invokeId)
            wireChild(child.id, engine, built.eventInvokeId ?: child.invokeId)
            // §scxml-6.4: the child's delayed sends are measured against the same
            // clock as ours, as the start of one makes them.
            engine.clock = clock
            enterTree(engine)
            engine.restoreAsSession(child.session, wallNowMs)
            val onComplete = completionCallback(child.id, engine, built.doneEvent)
            activeInvokes[child.id] = InvokeEntry(
                engine, Job(), built.autoforward, built.finalizeScript, onComplete, child.invokeId, child.document,
            )
            // SCE_MESH.md, Child Sessions in Mesh: the router of a resumed child is
            // owed, not asked for here. This machine is being restored, and its host
            // registers the factory of its children's routers only once the restore
            // has returned it ([registerChildMeshRouters]).
            owedChildMeshes.add(OwedChildMesh(engine, child.id, built.meshDocument))
        }
    }

    /** A resumed child whose router has yet to be asked of the factory. */
    private class OwedChildMesh(val child: StateMachineEngine<*, *>, val invokeId: String, val document: String)

    private val owedChildMeshes = mutableListOf<OwedChildMesh>()

    /**
     * What [saved] holds of the delayed sends still waiting, each as the entry
     * it arms (with its time to be set when it is armed) and the moment it
     * comes due, or the refusal that says which event this document does not
     * name. Armed as the send site that made it would have: an event for the
     * external queue as [scheduleSend] queues it, one for the internal queue
     * as [scheduleInternalSend] does, a host-served act as [scheduleHostSend].
     */
    private fun savedPending(saved: SavedState): List<Pair<Long, ScheduledSendEntry>> =
        saved.pending.mapIndexed { i, send ->
            fun event(name: String): E = resolveEventByName(name)
                ?: throw StateRefusal("pending[$i] is '$name', which the document does not name")
            // The event the sender is told of a send that finds no one to take it
            // (§scxml-C-1), which a due entry of this route raises.
            fun noOneTookIt(): E = resolveEventByName("error.communication")
                ?: throw StateRefusal("pending[$i] is a send to another session, and the document names no error.communication")
            val entry = when (val act = send.act) {
                is SavedAct.Parent -> ScheduledSendEntry(
                    fireTimeUs = 0L,
                    sequenceNum = 0L,
                    sendId = act.sendId,
                    event = null,
                    metadata = EventMetadata.EMPTY,
                    route = ScheduledRoute.Parent(act.event, act.data, noOneTookIt()),
                )
                is SavedAct.Child -> {
                    if (staticInvokes.none { it.first == act.invokeId }) {
                        throw StateRefusal("pending[$i] is a send to '${act.invokeId}', which the document does not invoke")
                    }
                    ScheduledSendEntry(
                        fireTimeUs = 0L,
                        sequenceNum = 0L,
                        sendId = act.sendId,
                        event = null,
                        metadata = EventMetadata.EMPTY,
                        route = ScheduledRoute.Invocation(act.invokeId, act.event, act.data, noOneTookIt()),
                    )
                }
                // docs/adr/0090, section 7: a waiting send to this session's queue
                // is this session's own, so the act names its sender, whose pair
                // the SCXML processor writes again. One of a format-1 text names
                // none, since that text holds no session id, and is armed as this
                // machine's own. An internal event carries neither.
                is SavedAct.Raise -> ScheduledSendEntry(
                    fireTimeUs = 0L,
                    sequenceNum = 0L,
                    sendId = act.sendId,
                    event = event(act.event),
                    metadata = EventMetadata.sentBy(act.sender ?: sessionIdentity, sendId = act.sendId, data = act.data),
                )
                is SavedAct.Internal -> ScheduledSendEntry(
                    fireTimeUs = 0L,
                    sequenceNum = 0L,
                    sendId = act.sendId,
                    event = event(act.event),
                    metadata = EventMetadata.internal(act.data),
                    route = ScheduledRoute.InternalQueue,
                )
                is SavedAct.Host -> ScheduledSendEntry(
                    fireTimeUs = 0L,
                    sequenceNum = 0L,
                    sendId = act.sendId,
                    event = null,
                    metadata = EventMetadata.EMPTY,
                    hostSend = HostSendRequest(
                        processorType = act.processorType,
                        eventName = act.event,
                        target = act.target,
                        content = act.content,
                        params = act.params,
                        sendId = act.sendId,
                        eventData = act.data,
                        invokeId = act.invokeId,
                        // A send that carries a value has no delay, so none is saved.
                        value = null,
                    ),
                )
            }
            send.due to entry
        }

    /**
     * What [saved] records for each `<history>`, read as the states of this
     * document, or the refusal that says which value is not one. A history the
     * document does not declare, and a value its history could not have
     * recorded — a state outside its parent, a compound state with two active
     * children ([validateHistory]) — are refused: a resumed machine entered
     * through a history must land in a configuration its document could have
     * been in.
     */
    private fun savedHistory(saved: SavedState): Map<HistoryId, List<S>> {
        val restored = LinkedHashMap<HistoryId, List<S>>()
        for ((id, names) in saved.history) {
            val history = resolveHistory(id)
                ?: throw StateRefusal("the saved state records the history '$id', which the document does not declare")
            val states = names.map { name ->
                resolveState(name)
                    ?: throw StateRefusal("the history '$id' records '$name', which the document does not name")
            }
            val parent = historyParentOf(history)
            val deep = historiesOf(parent).first { it.first == history }.second
            val verdict = validateHistory(
                parent,
                deep,
                states,
                ::parentOf,
                { !isCompoundState(it) && !isParallelState(it) },
                ::isParallelState,
                ::childStatesOf,
            )
            if (verdict != HistoryRejection.NONE) {
                throw StateRefusal("the history '$id' records states it could not have: ${verdict.reason}")
            }
            restored[history] = states
        }
        return restored
    }

    private fun savedConfiguration(saved: SavedState): Pair<List<S>, S> {
        fun state(id: String): S = resolveState(id) ?: throw StateRefusal("the document has no state '$id'")
        return saved.configuration.map(::state) to state(saved.current)
    }

    private fun savedExternal(saved: SavedState): List<QueuedEvent<E>> =
        saved.external.mapIndexed { i, e ->
            // The name a queued event arrived under (§scxml-5.10): the document's own
            // event for it, or the one it extends (§scxml-3.12.1).
            val event = resolveArrivingEvent(e.name)
                ?: throw StateRefusal("external[$i] is '${e.name}', which the document does not name")
            if (e.type !in setOf("internal", "external", "platform")) {
                throw StateRefusal("external[$i] has the type '${e.type}', which is not an event type")
            }
            // docs/adr/0090, section 7: the pair and the sender as the text holds
            // them, or as the table reads a format-1 or format-2 origin.
            QueuedEvent(
                event,
                EventMetadata(
                    name = arrivalNameOf(event, e.name),
                    data = e.data,
                    type = e.type,
                    sendId = e.sendId,
                    origin = e.origin,
                    sender = e.sender,
                    invokeId = e.invokeId,
                    hostInvokeToken = e.hostInvokeToken,
                ),
            )
        }

    /**
     * §scxml-6.2: Single tick — poll scheduler, tick children, process events.
     * Call repeatedly for tests with delayed sends (C++ tick() pattern).
     *
     * An owner-thread operation; it is also where what was posted to [inbox]
     * since the last call is applied, at the macrostep boundaries it reaches.
     */
    fun tick() {
        requireOwner("tick")
        if (isInFinalState) return
        // §scxml-3.13: one turn, one reading. Everything below judges due
        // against the instant this tick began, and everything the macrosteps
        // below arm is measured from it — so a tick dispatches what was due
        // when the host called it, and cannot be extended by how long it
        // takes to run (see [beginTurn]).
        val opened = beginTurn()
        try {
            // The same-instant bound is this call's own: a host that ticks again
            // at the same reading gets a budget of its own, as it does for the
            // external drain (see [promoteNextDueSend]).
            poppedDueAtReadingMs = -1L
            poppedDueAtReading = 0
            // §scxml-6.2: dispatch the due sends one macrostep apart rather than
            // queueing them together. `<cancel>` drops a send that has not been
            // delivered yet, and a host that ticked late holds several past their
            // fire times: queueing them all first makes every later one
            // undroppable before the earlier one's transitions have run. That is
            // how a settle timer — arm a long `<send delay>`, cancel it when the
            // short signal arrives first — delivers the event it was told to
            // cancel (measured 2026-08-19 on the Rust, Go and Python backends,
            // whose scheduler this one mirrors).
            while (promoteNextDueSend()) {
                runMainEventLoop()
                if (isInFinalState) {
                    cleanupCompletedInvokes()
                    return
                }
            }
            tickChildren()
            // §scxml-6.4's invokes are part of the main event loop and run
            // there, ahead of the external dequeue rather than after it.
            runMainEventLoop()
            cleanupCompletedInvokes()
        } finally {
            endTurn(opened)
        }
    }

    /**
     * How long until this machine next needs [tick], in microseconds. `0` means
     * a send is due now; `null` means nothing is owed.
     *
     * `needsEventScheduler` tells a host *which* entry point to drive the
     * machine with. This tells it *when*, and a host that cannot ask has only
     * one move left: pick a polling interval — which cannot straddle two fire
     * times it was never told about.
     *
     * Always `null` outside sync mode: there the loop waits for the earliest
     * waiting send and performs it itself ([awaitNextExternalEvent]), so the
     * host is owed no wake-up at all. The two modes disagree about who owns the
     * clock, and this answers for whichever one this engine is in.
     *
     * A restore that re-armed a host-run invocation owes the machine a tick
     * before any clock does: the invocation is started at the top of the first
     * macrostep and the deadline it keeps is armed there, so until that tick no
     * send is waiting and a host asleep on the answer would never drive the
     * machine at all. That is `0`, now.
     */
    fun timeUntilNextScheduledUs(): Long? {
        if (!syncMode) return null
        if (restoredHostInvokes.isNotEmpty()) return 0L
        val own = scheduledSends.firstOrNull()?.fireTimeUs
            ?.let { maxOf(0L, it - engineElapsedUs()) }

        // §scxml-6.4: an invoked child's deadlines are this machine's answer
        // too. In the synchronous mode the parent is what ticks its children —
        // they share this engine's clock instance — so a moment a child needs
        // is a moment the host must not step over. Reporting only `own` made
        // this a promise the engine could not keep: a host that advanced
        // straight to the next answer got there having skipped the child's
        // work, and if the parent's own next send was the document's failure
        // timer, the run reached it before the child could finish.
        //
        // Invisible until a host actually used the answer to decide how far to
        // jump. A host polling on a fixed interval never skipped anything, so
        // it never noticed it had been told the wrong number.
        var soonest = own
        for ((_, entry) in activeInvokes) {
            val childNext = entry.child.timeUntilNextScheduledUs() ?: continue
            soonest = if (soonest == null) childNext else minOf(soonest, childNext)
        }
        return soonest
    }

    /**
     * [timeUntilNextScheduledUs] in whole milliseconds, for a host whose timer
     * counts them: a wait that is no whole number of milliseconds is rounded
     * up, so a host that sleeps this long wakes with the deadline passed, never
     * before it.
     */
    fun timeUntilNextScheduledMs(): Long? = timeUntilNextScheduledUs()?.let(::usToMsCeil)

    /**
     * Move this engine's clock forward by [us] microseconds and run whatever
     * that made due (§scxml-6.2).
     *
     * The host-owned twin of [tick]: `tick` asks a clock that moves on its own
     * what time it is, this one *sets* what time it is and then ticks. A
     * machine driven exclusively through here has no dependency on the load of
     * the machine it runs on — the same sequence of calls produces the same
     * configuration every time.
     *
     * Requires a [ManualClock] in [clock], because that is the only kind of
     * clock a host can move. Calling it against the default [MonotonicClock]
     * is a programming error, not a no-op: it means the caller believes it owns
     * time and it does not, and the events it is waiting for will arrive on a
     * schedule it did not choose.
     *
     * An invoked child shares its parent's clock instance, so one call moves
     * parent and child together and both read the same absolute time
     * (§scxml-6.4).
     */
    fun advanceTimeUs(us: Long) {
        // Before the clock moves: a refused call must leave the engine's time as it was.
        requireOwner("advanceTimeUs")
        require(us >= 0L) { "advanceTimeUs requires a non-negative delta: $us" }
        val manual = clock as? ManualClock
            ?: error(
                "advanceTimeUs needs a ManualClock in `clock`; this engine has a " +
                    "${clock::class.simpleName}, whose time the host does not own. " +
                    "Install a ManualClock before initialize(), or drive this machine " +
                    "with tick() and timeUntilNextScheduledUs()"
            )
        manual.advanceUs(us)
        tick()
    }

    /**
     * [advanceTimeUs] by [ms] whole milliseconds, for a host whose steps are
     * counted in them.
     */
    fun advanceTimeMs(ms: Long) {
        requireOwner("advanceTimeMs")
        require(ms >= 0L) { "advanceTimeMs requires a non-negative delta: $ms" }
        advanceTimeUs(msToUs(ms))
    }

    /**
     * This engine's current reading of [clock], in microseconds since the
     * clock's origin.
     *
     * The absolute counterpart of [timeUntilNextScheduledUs]'s relative answer.
     * A host owning time through [ManualClock] uses it to say where in the run
     * it is; a host on the wall clock uses it to correlate an engine's
     * deadlines with its own log.
     */
    fun nowUs(): Long = engineElapsedUs()

    /**
     * [nowUs] in the whole milliseconds that have passed: the reading rounded
     * down, as a clock's face shows the last mark it passed.
     */
    fun nowMs(): Long = engineElapsedUs() / 1000

    /**
     * §scxml-3.1.2: how many events this engine took off the external queue
     * and discarded because no transition in any active state matched them.
     *
     * Discarding is what the clause requires. This is the part the clause does
     * not cover: the host that queued the event cannot otherwise tell that
     * outcome from a handled one, because a self transition, a targetless
     * internal transition and a discard all leave the configuration alone.
     * Comparing the count across a drive turns "the machine ignored what I
     * sent" into something the program can see.
     *
     * The C++ Interpreter has answered this all along (`processEvent`'s
     * `TransitionResult.success` and `getStatistics().failedTransitions`); this
     * is the generated engines' side of the same question. Unlike
     * [timeUntilNextScheduledUs] it answers in both modes — the coroutine mode
     * owns the clock, but neither mode owns the host's choice of event.
     *
     * Counts external-queue events only: an internal `<raise>` that matches
     * nothing has both its ends inside the document.
     */
    fun discardedExternalEvents(): Int = discardedExternalEventCount

    /**
     * The most recent event [discardedExternalEvents] counted, or `null` while
     * that count is zero.
     *
     * A count says something went nowhere; this says which thing did, which is
     * the question a host debugging a stalled supervisor actually has.
     */
    fun lastDiscardedEvent(): E? = lastDiscarded

    /**
     * Record which §scxml-B-2-8-1 rung the payload just bound got.
     *
     * Called by generated code immediately after it binds `_event`, because
     * that is the only moment the rung is known. Four of the five readings are
     * the ladder working and are recorded by being ignored; the fifth is the
     * one a host is wrong about.
     */
    fun notePayloadReading(event: E, reading: PayloadReading) {
        if (reading == PayloadReading.Undecodable) {
            undecodablePayloadCount++
            lastUndecodable = event
        }
    }

    /**
     * §scxml-B-2-8-1: how many events arrived carrying a payload that
     * announced itself as structure and that the datamodel could not read as
     * one.
     *
     * The clause requires the fallback: content the processor cannot interpret
     * becomes a space-normalized string. What it does not require — and what
     * nothing here used to provide — is any way for the host that SENT that
     * payload to learn its fields have stopped existing. The document reads
     * `_event.data.field`, gets nothing, assigns nothing, and the run
     * continues; measured 2026-08-22 on three independent Lua implementations,
     * a payload in Lua's own table syntax silently emptied every variable the
     * receiving transition assigned, including the one that primes the next
     * session.
     *
     * This backend has four script engines behind one interface, and which one
     * a document gets is the embedder's constructor argument. That choice used
     * to decide whether a lost payload was knowable; now all four report it.
     *
     * Counts only the reading a host can act on. Prose delivered as text is
     * the ladder working (W3C test 562) and is not counted, because a
     * diagnostic that fires when nothing is wrong is one nobody reads.
     */
    fun undecodablePayloads(): Int = undecodablePayloadCount

    /**
     * The most recent event [undecodablePayloads] counted, or `null` while
     * that count is zero. A count says something was lost; this says which
     * delivery lost it.
     */
    fun lastUndecodablePayload(): E? = lastUndecodable

    /**
     * Record one external event this machine will never look at.
     *
     * §scxml-D-mainEventLoop: the loop that would have dequeued it has ended, so
     * the event is not "pending" — it is over.
     */
    private fun noteUnseenEvent(event: E) {
        unseenExternalEventCount++
        lastUnseen = event
    }

    /**
     * Empty the external queue into the count above, at the moment the main
     * event loop ends: the run reached a top-level final state, or the host
     * stopped it ([stop]).
     *
     * Drained rather than left in place so each event is counted exactly once:
     * a host that keeps driving a halted machine would otherwise re-count the
     * same queue on every call, and a count that grows while nothing arrives
     * is a count nobody can use.
     */
    private fun recordUnseenExternalEvents() {
        while (externalEventQueue.isNotEmpty()) {
            noteUnseenEvent(externalEventQueue.removeFirst().event)
        }
    }

    /**
     * §scxml-3.13: how many external events the host handed this machine
     * that it never looked at, because it had already stopped.
     *
     * Appendix D's main event loop exits when the machine reaches a top-level
     * final state, and the clause is explicit that the interpreter is then
     * done. Refusing the event is therefore correct — and, exactly as with
     * [discardedExternalEvents] and [undecodablePayloads], being unable to SAY
     * it happened is not part of the clause.
     *
     * This is the count that separates the third explanation from the other
     * two. A host that sent an event and saw nothing move has three
     * candidates:
     *
     * | what happened | which count moves |
     * | --- | --- |
     * | dequeued, no transition matched | [discardedExternalEvents] |
     * | dequeued, a transition matched but its guard was false | neither |
     * | never dequeued — the machine had stopped | this one |
     *
     * This backend has a second reason to answer it. In coroutine mode `send`
     * writes to a channel that is CLOSED once the machine finishes, so the
     * event does not even reach a queue; the failure was a `trySend` result
     * nobody read.
     *
     * A run the host ends with [stop] is counted too: what its external queue
     * still holds when it stops, with the events its inbox held then.
     *
     * Measured 2026-08-22: a consumer reported a guarded transition that
     * "never fires", and four rewrites of the guard later the guard was still
     * the suspect. Driving the same document here fired it on the first try,
     * at that consumer's own pinned revision — so the difference was never the
     * guard, and nothing in this engine could have said so.
     */
    fun unseenExternalEvents(): Int = unseenExternalEventCount

    /**
     * The most recent event [unseenExternalEvents] counted, or `null` while
     * that count is zero. A count says an event went unlooked-at; this says
     * which one.
     */
    fun lastUnseenEvent(): E? = lastUnseen

    /**
     * §scxml-3.12.2: how many `error.*` events this engine raised that no
     * transition in any active state answered.
     *
     * The clause requires the processor to signal its own failures as `error.*`
     * events on the internal queue, and says in the same breath that "they are
     * ignored if no transition is found that matches them". Being ignored is
     * the clause. Being unable to say it happened is not, and the difference
     * matters to exactly one party: the host, which did not write the document,
     * cannot see the failure anywhere in the configuration, and is the only one
     * positioned to do something about it. A supervisor driving a machine whose
     * `<assign>` silently fails every round reads a plausible state forever.
     *
     * This is the sibling of [discardedExternalEvents], and the two are
     * deliberately separate counts rather than one. That one stops at the
     * external queue because an author's unmatched `<raise>` has both ends
     * inside the document; an error event's sender is the engine, so the same
     * reasoning does not reach it. An author's `<raise>` that matches nothing
     * is still not counted here.
     *
     * An error the document *did* answer is not counted either — the document
     * dealt with it, and its handling is visible in the configuration the host
     * can already read. What this counts is only the silent case.
     *
     * Answers in both drive modes: the internal queue has a single drain that
     * both modes run, as the external queue has a single step that takes an
     * event off it ([processNextExternalEvent]).
     *
     * The C++ Interpreter has answered this all along, through
     * `getLastStateMachineError()` and the message it raises `error.execution`
     * with; this is the generated engines' side of it.
     */
    fun unhandledErrorEvents(): Int = unhandledErrorEventCount

    /**
     * The most recent `error.*` event [unhandledErrorEvents] counted, or `null`
     * while that count is zero.
     *
     * Which error it was narrows a silent failure from "something in this
     * machine is broken" to a class: `error.execution` is the document's own
     * executable content failing, `error.communication` is a `<send>` or
     * `<invoke>` that could not reach its target — two different repairs, and a
     * count alone separates neither.
     */
    fun lastUnhandledError(): E? = lastUnhandledErrorEvent

    /**
     * §scxml-3.12.2: how many `error.*` events this engine refused to queue
     * because the error handler that raised them had been failing for
     * [MAX_ERROR_CASCADE_DEPTH] links running.
     *
     * The clause says an unmatched error event is ignored, and
     * [unhandledErrorEvents] is that case. This is its opposite and its worse
     * half: the document *does* match the error, and the handler fails the
     * same way every time. The failure raises `error.execution`, the same
     * transition answers it, and the drain never empties. Nothing in the
     * clause covers it — it bounds what happens to an error nobody wants, not
     * an error everybody wants and nobody can handle.
     *
     * Left to run, that is not a hang: it is a core at 100% forever. Measured
     * 2026-08-19 on a two-line document, the Python engine turned 37,000 links
     * a second while its configuration never moved — the exact reading an
     * unattended supervisor takes as healthy. This engine stopped at
     * [drainEventlessAndInternal]'s iteration ceiling instead of spinning, and
     * said nothing about it: bounded and silent is the same signal as
     * unbounded to the host reading it.
     *
     * A document that fails five hundred times cleanly counts zero here: the
     * chain is measured from *handler to handler*, not from failure to
     * failure, and any other internal event resets it.
     */
    fun errorCascadeEvents(): Int = errorCascadeEventCount

    /**
     * The most recent `error.*` event [errorCascadeEvents] refused, or `null`
     * while that count is zero.
     *
     * Which error it was names the repair: `error.execution` is a handler
     * whose own executable content fails, `error.communication` one that
     * answers an unreachable target by talking to it again.
     */
    fun lastErrorCascadeEvent(): E? = lastErrorCascade

    /**
     * How many macrosteps this engine stopped short because their chain was
     * still going after [MAX_MACROSTEP_MICROSTEPS] microsteps.
     *
     * The clause says a macrostep ends in a configuration where nothing is
     * enabled by NULL and no internal event is left, and the specification's
     * Principles and Constraints add that a macrostep *may not terminate* and
     * that this "is currently allowed". A document with a cyclic eventless
     * transition is therefore not malformed, and neither is one whose
     * `<raise>` answers itself; both are documents whose macrostep is
     * infinite, and an engine that runs either to the letter never returns.
     *
     * Both are counted here, because they are the same fact to a host: the
     * macrostep it just drove did not reach a stable configuration. Which
     * chain it was is what [lastTruncatedMacrostepState] points at.
     *
     * This engine does not run either to the letter, and it was the quietest
     * of the seven about it: the eventless ceiling in
     * [drainEventlessAndInternal] was silent until 2026-08-20 and the internal
     * one until the round after. Bounded and silent is the same signal as
     * unbounded to the host reading it — [currentState] answers with a state
     * the document names and the call returned. The configuration behind that
     * answer is not the stable one the clause promises.
     *
     * A document whose chain is a hundred microsteps long and then settles
     * counts zero: the ceiling is on microsteps *taken*, and the macrostep is
     * only counted here when the loop still had work after them — a transition
     * enabled by NULL, or an event left on the internal queue. Long chains are
     * ordinary; endless ones are not.
     */
    fun truncatedMacrosteps(): Int = truncatedMacrostepCount

    /**
     * The state this engine was in when it last stopped a macrostep that way,
     * or `null` while [truncatedMacrosteps] is zero.
     *
     * Which state it was is the whole repair: an endless chain is a closed
     * walk through the state graph, and this names one state on it — the
     * source of the transition that was refused, or the state the drain was
     * standing in when it stopped taking internal events. The count alone says
     * a document somewhere cannot settle; this says where to look.
     */
    fun lastTruncatedMacrostepState(): S? = lastTruncatedMacrostep

    /**
     * How many invocations of the main event loop this engine handed back with
     * an external event still queued, because the invocation had already taken
     * [maxExternalEventsPerCall] of them (ARCHITECTURE.md "External-Event
     * Budget").
     *
     * [truncatedMacrosteps] counts a macrostep that does not end; this counts
     * the other way a call fails to return: every macrostep ends, and each one
     * queues the event that starts the next (`<send event="again"/>`, no target,
     * answered by a transition that sends it again). The specification bounds
     * neither, and an engine that ran either to the letter would never return,
     * with [currentState] answering and no sign that anything went wrong. This
     * is that sign.
     *
     * Counted when the loop still had work after the budget. A call that takes
     * exactly the budget and empties the queue counts zero: a long backlog is
     * ordinary, an endless one is not. The events left queued stay queued, so a
     * host that calls again gets another budget and the machine goes on from
     * where it was; what the host learns is that this call did not reach quiet.
     *
     * A cut of the same-instant bound on the scheduler counts here too (see
     * [tick]). Synchronous mode only: the coroutine mode never returns to the
     * host, so there is no call to hand back.
     */
    fun truncatedEventChains(): Int = truncatedEventChainCount

    /**
     * The event at the head of the queue when this engine last handed a call
     * back that way, or `null` while [truncatedEventChains] is zero — and for a
     * cut of the scheduler whose due entry delivers no event of this machine's.
     * In a chain that sends itself an event it is that event: the count says a
     * call did not reach quiet and this says what it was still taking.
     */
    fun lastTruncatedEvent(): E? = lastTruncatedEventValue

    /** The most external events one invocation of the main event loop may take. */
    fun maxExternalEventsPerCall(): Int = maxExternalEventsPerCallValue

    /**
     * Let a host choose the budget of one invocation. A host that hands the
     * machine a backlog it means the machine to work through in one call knows
     * its size, and this engine does not. Settable at any time.
     *
     * Refused below one, and changes nothing: a budget that takes no event is a
     * machine that cannot run, not a stricter one — every call would hand
     * control back with the queue untouched and say it had been cut.
     */
    fun setMaxExternalEventsPerCall(limit: Int) {
        require(limit >= 1) {
            "the budget of one call is a whole number of events, at least one; got $limit"
        }
        maxExternalEventsPerCallValue = limit
    }

    /**
     * Sets the most microsteps one macrostep of this machine takes before it is
     * stopped (a thousand where never set), which a host that has proven the
     * length of its document's macrosteps sets to that length (docs/adr/0242,
     * D6). Refused below one, and changes nothing.
     */
    fun setMaxMicrostepsPerMacrostep(microsteps: Int) {
        require(microsteps >= 1) {
            "a macrostep takes a whole number of microsteps, at least one; got $microsteps"
        }
        maxMicrostepsPerMacrostep = microsteps
    }

    /**
     * Say that a call was handed back with work still waiting: the count, and
     * what it was still taking. The bound itself is enforced by the caller; this
     * is only the report.
     */
    private fun recordTruncatedEventChain(head: E?) {
        truncatedEventChainCount++
        lastTruncatedEventValue = head
    }

    /**
     * Destroy script engine session and release resources (sync mode cleanup).
     * Call after test assertions. Does not reset state — [currentState] remains readable.
     *
     * Like [stop], it does not run beside a macrostep of the same engine.
     */
    fun cleanup() {
        withMacrostepLock(macrostepLock) {
            // A child session is released with its parent and never runs again:
            // its inbox closes, applying what it holds as at the end of a run, and
            // it leaves the tree's directory ([closeInbox]). A root keeps its inbox
            // open for its next run.
            if (assignedSessionId != null) closeInbox()
            scheduledSends.clear()
            externalEventQueue.clear()
            for ((_, entry) in activeInvokes) {
                entry.child.cleanup()
            }
            activeInvokes.clear()
            pendingInvokes.clear()
            releaseScriptSession()
        }
    }

    /**
     * C++ PullScheduler::popReadyEvent pattern — take the single earliest due
     * entry off the time-ordered queue, returning whether one was taken.
     *
     * One per call because [tick] runs a macrostep between them: a `<cancel>`
     * performed by an earlier send's transitions must still reach a later one
     * that has not been queued yet.
     */
    private fun promoteNextDueSend(): Boolean {
        val now = engineElapsedUs()
        if (scheduledSends.isEmpty() || scheduledSends.first().fireTimeUs > now) {
            return false
        }
        // A scheduler that can deliver an entry due at the instant it is popping
        // is a drain that refills itself: an entry a handler re-arms at that same
        // reading (a `delay` of zero, which reaches this scheduler here, or a
        // `delayexpr` that evaluates to zero) is due now, so [tick] pops it in
        // the same call, and each pass takes ONE event, so the budget on the
        // external drain never trips. The pops of entries due AT the reading are
        // bounded by the same budget, reset when the reading advances
        // (ARCHITECTURE.md "External-Event Budget", rule 5).
        //
        // Entries due AT the reading, not every entry popped at it: the reading
        // is latched for the whole tick, so a host that jumps the clock a long
        // way pops every entry that came due on the way at ONE reading, and those
        // are due at earlier instants. A handler arms relative to the latched
        // reading, so what it arms is due at the reading itself or after it, and
        // only the first kind can be popped by this tick. A clock the host moved
        // is bounded by how far it moved and is not cut.
        val next = scheduledSends.first()
        if (next.fireTimeUs == now) {
            if (poppedDueAtReadingMs != now) {
                poppedDueAtReadingMs = now
                poppedDueAtReading = 0
            }
            if (poppedDueAtReading >= maxExternalEventsPerCallValue) {
                // Justification (UNCHECKED_CAST): scheduledSends erases the event
                // type to Any; an entry that delivers an event of this machine's
                // own (no route, or the internal queue) holds an E, by the same
                // construction [promoteNextDueSend] relies on below.
                val ownsEvent = next.hostSend == null && next.hostInvokeDeadline == null &&
                    (next.route == null || next.route == ScheduledRoute.InternalQueue)
                @Suppress("UNCHECKED_CAST")
                recordTruncatedEventChain(if (ownsEvent) next.event as E else null)
                return false
            }
            poppedDueAtReading++
        }
        val entry = scheduledSends.removeAt(0)
        if (entry.hostSend != null) {
            // §scxml-6.2.4: the wait is over, so now the act happens.
            performDeferredHostSend(entry.hostSend)
        } else if (entry.hostInvokeDeadline != null) {
            expireHostInvoke(entry.hostInvokeDeadline)
        } else if (entry.route != null) {
            deliverRouted(entry, entry.route)
        } else {
            // Justification (UNCHECKED_CAST): scheduledSends erases the
            // event type to Any to share the queue across parent-send and
            // self-send entries; the producer-side scheduleSend() only
            // accepts E, so the cast back to E is type-safe by
            // construction.
            @Suppress("UNCHECKED_CAST")
            enqueueExternal(QueuedEvent(entry.event as E, entry.metadata))
        }
        return true
    }

    /**
     * §scxml-6.2.4 + §scxml-C-1: deliver a due entry to the target its send
     * resolved. An invocation that is no longer running — cancelled, or at its
     * final state — cannot take the event, and the sender hears so as
     * `error.communication` carrying the send id, as it would had the send not
     * been delayed.
     */
    private fun deliverRouted(entry: ScheduledSendEntry, route: ScheduledRoute) {
        // Justification (UNCHECKED_CAST): the producers below — scheduleInternalSend
        // and scheduleChildSend — accept only E for the entry's event and for the
        // unreachable event, so the casts back to E are type-safe by construction.
        @Suppress("UNCHECKED_CAST")
        when (route) {
            // An event on the internal queue is an internal event, whose origin
            // the processor leaves blank and which names no sender (docs/adr/0090).
            ScheduledRoute.InternalQueue -> raiseInternal(entry.event as E, entry.metadata.copy(sender = null))
            is ScheduledRoute.Parent -> deliverToParent(route, entry.sendId)
            is ScheduledRoute.Invocation ->
                if (!sendToChild(route.invokeId, route.eventName, route.eventData)) {
                    raisePlatformError(
                        route.unreachable as E,
                        ErrorReason.TARGET_UNREACHABLE,
                        "<send target='#_${route.invokeId}'> names an invocation that is not running",
                        entry.sendId
                    )
                }
            is ScheduledRoute.Session ->
                if (!deliverToChildSession(route.sessionId, route.eventName, route.eventData)) {
                    raisePlatformError(
                        route.unreachable as E,
                        ErrorReason.TARGET_UNREACHABLE,
                        "<send> names a session that was no longer running when its delay elapsed",
                        entry.sendId
                    )
                }
        }
    }

    /**
     * §scxml-6.2.4 + §scxml-C-1: send to a target value read at run time.
     *
     * A `targetexpr` is a target: whatever value it yields is routed as the
     * same value written in `target` is — [SendHelper.classifyTarget] reads it,
     * the table C++ `SendHelper::classifyTarget` holds — sent at once or, with
     * a positive [delayUs], from the scheduler through [deliverRouted] when it
     * comes due. An invocation or a session the value names that is not running
     * now is reported now; one that ends while a delayed send waits is reported
     * when it comes due, as [communicationError].
     *
     * [event] is this machine's spelling of the event, for its own queues; a
     * child or a parent resolves [eventName].
     */
    protected fun sendToTarget(
        target: String,
        event: E?,
        eventName: String,
        eventData: String,
        delayUs: Long,
        sendId: String,
        communicationError: E,
    ): TargetSendOutcome {
        val own = sessionIdentity
        val delayed = delayUs > 0
        val route: ScheduledRoute = when (val resolved = SendHelper.classifyTarget(target, own)) {
            SendHelper.SendTarget.Unsupported, SendHelper.SendTarget.Mesh -> return TargetSendOutcome.UNSUPPORTED
            SendHelper.SendTarget.Unreachable -> return TargetSendOutcome.UNREACHABLE
            SendHelper.SendTarget.SelfExternal -> {
                if (event != null) {
                    // §scxml-5.10: [event] is the member the sender's name resolved
                    // to in THIS machine's document, so its own queues are told the
                    // name it was sent under when the member is not called that.
                    // §scxml-C-1: the SCXML processor writes this session's pair.
                    val metadata = EventMetadata.sentBy(own, sendId = sendId, data = eventData)
                        .copy(name = arrivalNameOf(event, eventName))
                    if (delayed) scheduleSend(sendId, delayUs, event, metadata) else send(event, metadata)
                }
                return TargetSendOutcome.SENT
            }
            SendHelper.SendTarget.Internal -> {
                if (event != null) {
                    val metadata = EventMetadata.internal(eventData).copy(name = arrivalNameOf(event, eventName))
                    if (delayed) scheduleInternalSend(sendId, delayUs, event, metadata) else raiseInternal(event, metadata)
                }
                return TargetSendOutcome.SENT
            }
            SendHelper.SendTarget.Parent -> {
                if (onSendToParent == null) return TargetSendOutcome.UNREACHABLE
                ScheduledRoute.Parent(eventName, eventData, communicationError)
            }
            is SendHelper.SendTarget.Invocation -> {
                if (!isInvocationRunning(resolved.invokeId)) return TargetSendOutcome.UNREACHABLE
                ScheduledRoute.Invocation(resolved.invokeId, eventName, eventData, communicationError)
            }
            is SendHelper.SendTarget.Session -> when {
                // §scxml-C-1: the location the session that invoked this one
                // publishes is a target, as `#_parent` is — the address a reply
                // to an event the parent sent goes to (docs/adr/0090).
                isParentSession(resolved.sessionId) -> ScheduledRoute.Parent(eventName, eventData, communicationError)
                isChildSessionRunning(resolved.sessionId) ->
                    ScheduledRoute.Session(resolved.sessionId, eventName, eventData, communicationError)
                else -> return TargetSendOutcome.UNREACHABLE
            }
        }
        if (delayed) {
            queueScheduledSend(sendId, delayUs, null, EventMetadata.EMPTY, route)
            return TargetSendOutcome.SENT
        }
        val delivered = when (route) {
            ScheduledRoute.InternalQueue -> true
            is ScheduledRoute.Parent -> {
                // Checked above: the parent was there when the route was chosen.
                onSendToParent?.invoke(route.eventName, route.eventData)
                true
            }
            is ScheduledRoute.Invocation -> sendToChild(route.invokeId, route.eventName, route.eventData)
            is ScheduledRoute.Session -> deliverToChildSession(route.sessionId, route.eventName, route.eventData)
        }
        return if (delivered) TargetSendOutcome.SENT else TargetSendOutcome.UNREACHABLE
    }

    /**
     * §scxml-6.4 + §scxml-C-1: whether `#_<invokeid>` names an invocation
     * running now — one whose session has reached its final state has ended.
     */
    private fun isInvocationRunning(invokeId: String): Boolean =
        activeInvokes[invokeId]?.child?.isInFinalState == false

    /**
     * §scxml-C-1: whether [childSessionId] names a child of this machine that
     * is running now — the test [deliverToChildSession] makes.
     */
    private fun isChildSessionRunning(childSessionId: String): Boolean =
        childSessionId.isNotEmpty() &&
            activeInvokes.values.any { it.child.sessionIdentity == childSessionId && !it.child.isInFinalState }

    /**
     * Whether [sessionId] names the session that invoked this one
     * and still reaches it — the parent the location an event it sent this
     * session names ([EventMetadata.origin]) belongs to. A session its host
     * started, and one its parent cut off ([cancelInvoke]), has none.
     */
    private fun isParentSession(sessionId: String): Boolean =
        onSendToParent != null && sessionId.isNotEmpty() && sessionId == parentSessionId

    /**
     * Queue a waiting send in [scheduledSends], replacing any send of the same
     * id the document wrote. [route] is `null` for an event of this machine's own
     * external queue.
     *
     * A send the document gave no id is known by one the build made up for the
     * element (`__send_<n>`), the same for every execution of it, so it names no
     * send the document can cancel and says nothing about which of its
     * executions replaces which: each is its own waiting send. A machine that
     * arms the same `<send delay>` for one client after another, each to expire
     * its own entry, has them all pending, as it does on every other engine.
     */
    private fun queueScheduledSend(
        sendId: String,
        delayUs: Long,
        event: E?,
        metadata: EventMetadata,
        route: ScheduledRoute?,
    ) {
        if (!sendId.startsWith(BUILD_SEND_ID_PREFIX)) {
            cancelSend(sendId)
        }
        scheduledSends.add(ScheduledSendEntry(
            fireTimeUs = saturatingAdd(engineElapsedUs(), delayUs),
            sequenceNum = schedulerSequence++,
            sendId = sendId,
            event = event,
            metadata = metadata,
            route = route
        ))
        scheduledSends.sortWith(compareBy<ScheduledSendEntry> { it.fireTimeUs }.thenBy { it.sequenceNum })
    }

    /**
     * §scxml-6.4: a `<send>` delivered to an invoked child is processed by it
     * now, as the C++ AOT does (`raiseExternal` then `step`), not at the next
     * [tickChildren]. [tick] delivers every due send before it ticks the
     * children, so a child left holding an earlier event until then would be
     * judged — and addressed — by a later delayed send as if that earlier
     * event had not arrived: a `stop` sent at once and a delayed send due
     * after it would reach the child in the wrong order, and the delayed one
     * would find a child still running that should have ended (§scxml-C-1).
     *
     * Only the synchronous mode needs this; an asynchronous child runs its own
     * loop. The child's turn is this machine's, so a delay it arms is measured
     * from the same instant as one armed here.
     */
    private fun settleDeliveredChild(entry: InvokeEntry) {
        val child = entry.child
        if (!child.syncMode || child.isInFinalState) return
        // SCE_MESH.md, Child Sessions in Mesh: what arrived for the child on the
        // router it was given, before its macrostep.
        child.applyMeshCalls()
        child.runDelivered(engineElapsedUs())
        if (child.isInFinalState) {
            entry.onComplete?.invoke()
        }
    }

    /** The child half of [settleDeliveredChild]: run the queue in [nowUs]'s turn. */
    private fun runDelivered(nowUs: Long) {
        val opened = turnNowUs == null
        if (opened) startTurn(nowUs)
        try {
            runMainEventLoop()
            cleanupCompletedInvokes()
        } finally {
            endTurn(opened)
        }
    }

    /**
     * C++ tickChildren pattern — tick all active child SMs. Each child's tick
     * applies what was posted to its inbox at its macrostep boundary, so a post
     * for a child, which wakes the tree's owner, is applied by the owner's next
     * [tick] (ARCHITECTURE.md "Engine Threading", item 4).
     */
    private fun tickChildren() {
        for ((_, entry) in activeInvokes.toList()) {
            if (entry.child.isInFinalState) continue
            // SCE_MESH.md, Child Sessions in Mesh: what arrived for the child on
            // the router it was given, before its macrostep.
            entry.child.applyMeshCalls()
            entry.child.tick()
            if (entry.child.isInFinalState) {
                entry.onComplete?.invoke()
            }
        }
    }

    /**
     * C++ initialize() macrostep loop: eventless + internal + external until stable.
     * Matches: checkEventlessTransitions() → executePendingInvokes() → external dequeue → loop
     */
    /**
     * §scxml-D-mainEventLoop: the outer loop, and the only place
     * the sync entry points ([initialize], [tick]) express macrostep semantics.
     *
     * Appendix D names the external queue exactly once per iteration and it is
     * *after* `invoke(inv)`:
     *
     * ```
     * while running:
     *     while running and not macrostepDone:      # eventless + internal only
     *         ... selectEventlessTransitions() / internalQueue.dequeue() ...
     *     for state in statesToInvoke.sort(entryOrder):
     *         for inv in state.invoke.sort(documentOrder):
     *             invoke(inv)
     *     statesToInvoke.clear()
     *     if not internalQueue.isEmpty(): continue
     *     externalEvent = externalQueue.dequeue()
     * ```
     *
     * Folding the external drain into the macrostep-completion loop instead is
     * a different algorithm, not a shorter one. The invoked children do not
     * exist yet while that drain runs, so everything `<onentry>` queued for
     * this session on the way in is consumed with no `autoforward` child to
     * receive it — and there is no later point at which it is delivered. One
     * external event per iteration for the same reason: a state entered by
     * event N's transition must have its invokes started before N+1 comes off
     * the queue.
     */
    private fun runMainEventLoop() {
        // External events this invocation has taken off the queue, against
        // [maxExternalEventsPerCall]. A local, because the budget is one
        // invocation's: a cut leaves the queue as it is and the next invocation
        // gets a budget of its own (ARCHITECTURE.md "External-Event Budget").
        var taken = 0
        while (true) {
            completeMacrostep()
            if (isInFinalState) {
                // §scxml-D-mainEventLoop ends here, and
                // whatever the host put on the external queue ends with it.
                // That is the clause: a machine that reached a top-level final
                // state has exited the interpreter. Saying nothing about it is
                // not the clause — see [unseenExternalEvents]. The queue was
                // counted when the run ended ([flushPendingFinalState]), in this
                // mode and in the coroutine mode alike, and what was posted
                // before the run ended was applied when the final state closed
                // the inbox ([closeInbox]), each event counted there once. The
                // last boundary was published at the same point, before the
                // exit emptied the configuration.
                break
            }
            // §scxml-D-mainEventLoop: the macrostep is complete — the point just
            // before the external dequeue.
            macrostepSettled()
            // What other threads posted since the last boundary joins the external
            // queue here, in the order it was posted (docs/adr/0084).
            drainInbox()
            if (externalEventQueue.isEmpty()) break
            // Every macrostep this loop runs ends, so [MAX_MACROSTEP_MICROSTEPS]
            // bounds none of this: a machine that sends itself an external event
            // on every one never empties the queue. Past the budget the queue is
            // left exactly as it is and the call hands back, counted.
            if (taken >= maxExternalEventsPerCallValue) {
                recordTruncatedEventChain(externalEventQueue.first().event)
                break
            }
            taken++
            processNextExternalEvent(externalEventQueue.removeFirst())
        }
    }

    /**
     * §scxml-D-mainEventLoop: complete a macrostep — everything the loop does
     * before it may touch the external queue. Drain the eventless transitions
     * and internal events, start the invokes the macrostep's entries armed,
     * and go back to the drain while invoking left internal events: an
     * invocation that cannot start raises `error.execution`, and a child that
     * completed at once has raised `done.invoke`, and the clause handles both
     * before the next external event. Stops at a top-level final state, which
     * starts nothing, as the clause's `running` check does.
     *
     * One body for the three places a macrostep ends — the synchronous loop
     * ([runMainEventLoop]), the coroutine mode's first macrostep ([start]) and
     * every later one ([finishMacrostep]) — because the coroutine mode had its
     * own copy of the first half and none of the second, and so ran one
     * document in a different order from the synchronous loop.
     *
     * Not back to the drain when this macrostep was already stopped at the
     * ceiling: the queue is non-empty because the drain refused it, so looping
     * back is a spin that takes no microstep, says nothing, and never ends.
     * Falling through to the external dequeue instead is what keeps a machine
     * inside an endless chain reachable at all — the event that rescues it is
     * on that queue, and the clause's priority would otherwise hold it behind
     * a chain that never ends.
     */
    private fun completeMacrostep() {
        while (true) {
            drainEventlessAndInternal()
            if (isInFinalState) return
            // §scxml-6.4: invokes for states entered during this macrostep.
            executePendingInvokes()
            if (internalEventQueue.isEmpty() || macrostepTruncated) return
        }
    }

    /**
     * §scxml-D-mainEventLoop: take [queued], the one event just removed from
     * the external queue, run the preliminary `<finalize>` / autoforward step
     * against it, then select transitions.
     *
     * §scxml-6.4.2 fixes where both preliminary acts happen: `<finalize>` runs
     * "right before it removes the event from the event queue for processing",
     * and an autoforward child is sent its copy "at the point at which it
     * removes it from the external event queue". Both are this dequeue.
     *
     * One body for both driving modes, which differ only in how the event comes
     * off the queue: the synchronous loop ([runMainEventLoop]) removes it while
     * the queue holds one, and the coroutine mode's loop ([start]) waits for
     * one ([awaitNextExternalEvent]). Each completes the macrostep afterwards
     * by the one body that completes every macrostep ([completeMacrostep]).
     * The coroutine mode had a copy of this step of its own, which released
     * the microstep ceiling after the door rather than before it, and ran no
     * macrostep completion after a refused delivery, so one document ran
     * differently in the two modes.
     */
    private fun processNextExternalEvent(queued: QueuedEvent<E>) {
        // §scxml-6.4: a host-run invocation's `done.invoke` counts only when
        // [completeHostInvoke] confirmed the invocation was still running and
        // stamped its token. Without the stamp it may be a cancelled run's late
        // reply, which the processor ignores — so it is refused here, counted,
        // and never reaches transition selection.
        if (refusesHostInvokeCompletion(queued)) return
        // Taking an event off the external queue is
        // where a macrostep begins, so it is where the previous one's ceiling
        // stops applying. A machine left inside an endless chain gets a full
        // budget for each event it is given, and each refusal is counted
        // separately — which is what tells a host that spins once from one
        // that spins on everything.
        //
        // Here and not at the entry to [runMainEventLoop], which reads like
        // the more general boundary and is not one: a machine whose chain was
        // refused would spend a whole budget re-walking it before it ever
        // looked at the event the host sent to get it out. The refused events
        // stay queued either way — this is where the budget that drains them
        // comes back. Nor where a scheduled act is performed: an act is not an
        // event taken off this queue, and starts no budget of its own, in
        // either mode.
        macrostepTruncated = false
        macrostepMicrostepsTaken = 0
        // The door comes first (docs/adr/0086, section 4.2): a delivery whose
        // data does not fit its type is refused whole. The `error.execution`
        // taken in its place is the engine's own error, so no `<finalize>` or
        // autoforward runs for it, and it is answered as one off the internal
        // queue is.
        val taken = bindTypedPayload(queued) ?: run {
            // Nothing is taken in its place, and it is not dropped unseen: it is
            // counted as a discarded external event, the hook every lane shares
            // for an external event that moved nothing (docs/adr/0086, section 4.2).
            discardedExternalEventCount++
            lastDiscarded = queued.event
            return
        }
        if (taken !== queued) {
            // docs/adr/0115, D4: what the external step takes is the
            // `error.execution` taken in the delivery's place, under its own name.
            traceBegin(TraceStepKind.EXTERNAL, taken.event)
            answerInternal(taken.event)
            traceEnd()
            return
        }
        // docs/adr/0115, D4: the event taken off the external queue is a step,
        // with the microstep it selects or none.
        traceBegin(TraceStepKind.EXTERNAL, queued.event)
        executeFinalizeForChildEvent(queued.event)
        autoForwardEvent(queued.event, queued.metadata)
        // §scxml-3.1.2: discarding an event no transition matched is the rule;
        // being unable to say so is not part of the rule. The host that queued
        // this event is the one party that cannot see the outcome — a discard
        // leaves the configuration exactly as a self transition does — and the
        // party that got the event wrong. Counted for the external queue only:
        // an internal `<raise>` that matches nothing has both its ends inside
        // the document.
        if (!takeEvent(queued.event)) {
            discardedExternalEventCount++
            lastDiscarded = queued.event
        }
        traceEnd()
    }

    /**
     * Stop the event processing loop.
     *
     * Cancels the coroutine, exits the run, and closes the inbox after what it
     * holds is applied as a direct call on the owner would be now ([closeInbox],
     * ARCHITECTURE.md "Engine Threading"): a post after this is refused, an
     * ending held finds its invocation over, and an event held joins the
     * external queue. What that queue still holds is never dequeued, and is
     * counted ([unseenExternalEvents]) as the queue of a run that ended is. The
     * engine has no owner afterwards, and can be restarted with [start] or
     * [initialize]. In the synchronous mode it is the owner's to call: the exit
     * and what the inbox held are applied by owner-thread operations.
     *
     * It does not return while the coroutine is in the middle of a macrostep:
     * cancelling does not interrupt one, and the teardown below clears the state
     * that macrostep is using, so it waits for the macrostep to end. A macrostep
     * is bounded (the microstep and external-event budgets), and what [stop]
     * waits for is never a deadline or an event — the coroutine holds the lock
     * only between two suspensions. A handler the engine calls from inside a
     * macrostep may stop the engine it was called by: the lock is reentrant.
     */
    fun stop() {
        // Before the lock is asked for, so a stretch of the loop that is waiting
        // for it finds the cancellation when it gets it ([underMacrostepLock]).
        job?.cancel()
        job = null
        withMacrostepLock(macrostepLock) {
            // §scxml-D-exitInterpreter: a run the host stops is exited as one that
            // ended — every active state's `onExit` runs, innermost first, while
            // the script session its content needs still exists. A run that
            // already ended has an empty configuration and exits nothing.
            exitInterpreter()
            engineScope = null
            // After the exit, so a held ending is refused by the token check of
            // an invocation the exit cancelled (§scxml-6.4).
            closeInbox()
            // §scxml-6.4: Cancel all active invokes
            for ((_, entry) in activeInvokes) {
                // Cut off before the stop, as in [cancelInvoke].
                entry.child.onSendToParent = null
                entry.child.stop()
                entry.monitorJob.cancel()
                entry.child.detachMesh()
            }
            activeInvokes.clear()
            pendingInvokes.clear()
            // §scxml-B-1: the script session is NOT destroyed here. A run ended by
            // stop() leaves its datamodel readable, as one that ended in a
            // top-level final does; [cleanup] releases it, and so does the next
            // run's start ([establishScriptSessionForStart]).
            // Reset state for stop/start reuse. What each `<history>` recorded
            // belongs to the session that is ending (§scxml-3.10): a restarted
            // machine is a new session, and one that remembered would enter a
            // history's recorded configuration where the document says default.
            configuration.clear()
            historyValues.clear()
            pendingFinalState = false
            internalEventQueue.clear()
            // §scxml-D-mainEventLoop: the loop that would dequeue these has ended.
            // Counted, with what the inbox held, rather than dropped unsaid.
            recordUnseenExternalEvents()
            scheduledSends.clear()
            syncMode = false
            confinement = Confinement.Unowned
            completion = CompletableDeferred()
        }
    }

    // --- Internal Event Queue (for <raise>) ---

    /**
     * §scxml-3.12.1: Raise an internal event (processed before external events).
     *
     * Called from generated onEntry/onExit/executeTransitionContent code.
     * Always called from the microstep coroutine (single-threaded access).
     * Default metadata type = "internal" per §scxml-5.10.
     */
    protected fun raiseInternal(event: E) {
        enqueueInternal(event, EventMetadata.internal())
    }

    /**
     * The single point every internal event passes through, so the one
     * decision the engine makes about them is made once.
     *
     * An `error.*` event raised while an error handler is running is refused
     * once the chain reaches [MAX_ERROR_CASCADE_DEPTH] — see
     * [errorCascadeEvents] for why the engine is the one that has to stop it.
     * Only the engine's own error events are refused: an author's `<raise>`
     * inside an error handler is the document doing its job and rides the
     * queue like any other.
     */
    private fun enqueueInternal(event: E, metadata: EventMetadata) {
        // §scxml-3.12.2 names the error events this refuses; the clause itself
        // is silent on a handler that fails, which is why the ceiling is a
        // choice this engine documents rather than a rule it implements.
        val name = eventNameOf(event)
        if (handlingErrorEvent && name != null && isErrorEvent(name)) {
            errorCascadeDepth++
            if (errorCascadeDepth >= MAX_ERROR_CASCADE_DEPTH) {
                errorCascadeEventCount++
                lastErrorCascade = event
                return
            }
        }
        internalEventQueue.addLast(QueuedEvent(event, metadata))
    }

    /**
     * §scxml-5.10: Raise an internal event with explicit metadata.
     *
     * Used for platform events (done.state, error.*) and events carrying data.
     */
    protected fun raiseInternal(event: E, metadata: EventMetadata) {
        enqueueInternal(event, metadata)
    }

    /**
     * Raise an `error.*` event this engine itself produced, carrying what failed.
     *
     * The single way generated code raises a platform error, so the two things
     * such an event owes its reader are filled in one place rather than at each
     * site that happens to remember:
     *
     *  * `_event.type` is `"platform"`. The one-argument [raiseInternal] above
     *    defaults to `EventMetadata.internal()`, and most generated error sites
     *    called it — so an event the PROCESSOR raised was labelled as one the
     *    document asked for.
     *  * `_event.data` is the record SCE_MESH.md section 10.7.1 pins for an
     *    `error.*` event (docs/adr/0106, #111): `errorName` (the event, read
     *    from the code by [errorName]), `reason` ([reason], by the
     *    vocabulary's declared name) and `detail` ([detail]), so a document
     *    that answers `error.execution` reads the code without parsing a
     *    sentence.
     *
     * [sendId] is for the `<send>` failures the spec requires it on (test 332);
     * it stays blank everywhere else.
     *
     * [detail] names the failing construct and is a literal formed at
     * generation time, never the script engine's own error text — the dynamic
     * detail belongs on the log line beside the call.
     */
    protected fun raisePlatformError(event: E, reason: ErrorReason, detail: String, sendId: String = "") {
        // §scxml-3.12.2: the processor signals its own failures as `error.*`,
        // and "platforms MAY include additional information about the nature of
        // the error in the 'data' field". Cited in the body so the ledger binds
        // it to this symbol.
        enqueueInternal(
            event,
            EventMetadata(data = errorData(reason, detail), type = "platform", sendId = sendId)
        )
    }

    // --- Delayed Send Support ---

    /**
     * §scxml-6.2: Schedule a delayed event send.
     *
     * @param sendId Identifier for cancellation via `<cancel>`
     * @param delayUs Delay in microseconds
     * @param event Event to send after delay
     */
    protected fun scheduleSend(sendId: String, delayUs: Long, event: E) {
        scheduleSend(sendId, delayUs, event, EventMetadata.EMPTY)
    }

    /**
     * §scxml-6.2: Schedule a delayed event send with metadata.
     *
     * Recorded in [scheduledSends] in both modes, the C++ PullScheduler pattern:
     * one time-ordered list with a sequence number, so sends of one delay arrive
     * in the order they were sent, and one thread — the one this machine's
     * macrosteps run on — reads and writes it. In coroutine mode that thread
     * performs what has come due ([awaitNextExternalEvent]), as it does for every
     * other waiting act. Each send used to be a coroutine of its own that slept
     * and then handed its event to the channel: the order sends of one delay
     * arrived in was the order the pool woke those coroutines in, and the map
     * of jobs was written by the loop and by every woken coroutine at once.
     */
    protected fun scheduleSend(sendId: String, delayUs: Long, event: E, metadata: EventMetadata) {
        queueScheduledSend(sendId, delayUs, event, metadata, null)
    }

    /**
     * §scxml-6.3: Cancel a delayed event send.
     *
     * @param sendId Identifier of the send to cancel
     */
    protected fun cancelSend(sendId: String) {
        // Every delayed send — a plain one, a host-served one (a delayed BasicHTTP
        // one included), a routed one — is in [scheduledSends], in both modes, so
        // a `<cancel>` looks there and nowhere else (§scxml-6.3). A host-run
        // invocation's deadline also carries an empty id, and a `<cancel
        // sendidexpr>` that evaluates to "" must not reach it.
        scheduledSends.removeAll { it.hostInvokeDeadline == null && it.sendId == sendId }
    }

    /**
     * §scxml-6.4 (test187): schedule a delayed send to the parent, cancelled
     * when this session stops. Whether there is a parent is judged when the
     * entry comes due; a session its host started has none, and [unreachable]
     * — this machine's `error.communication` — is raised with the send id
     * (§scxml-C-1), as for an invocation that is no longer running.
     */
    protected fun scheduleParentSend(
        sendId: String,
        delayUs: Long,
        eventName: String,
        eventData: String,
        unreachable: E
    ) {
        // In [scheduledSends] in both modes, as a host-served send is: the
        // coroutine loop performs due entries on its own thread
        // ([awaitNextExternalEvent]), so the parent is reached from the one
        // thread this machine's macrosteps run on.
        val route = ScheduledRoute.Parent(eventName, eventData, unreachable)
        if (delayUs <= 0) {
            cancelSend(sendId)
            deliverToParent(route, sendId)
            return
        }
        queueScheduledSend(sendId, delayUs, null, EventMetadata.EMPTY, route)
    }

    /** Hand a due parent send over, or report that there is no parent to take it. */
    private fun deliverToParent(route: ScheduledRoute.Parent, sendId: String) {
        val toParent = onSendToParent
        if (toParent == null) {
            // Justification (UNCHECKED_CAST): [scheduleParentSend] accepts only
            // E for the unreachable event.
            @Suppress("UNCHECKED_CAST")
            raisePlatformError(
                route.unreachable as E,
                ErrorReason.TARGET_UNREACHABLE,
                "<send target='#_parent'> has no parent session to reach",
                sendId
            )
            return
        }
        toParent(route.eventName, route.eventData)
    }

    /**
     * §scxml-6.2.4: schedule a delayed `#_internal` send. When it comes due the
     * event joins this machine's internal queue, as the same send without a
     * delay would — the delay does not turn it into an external event.
     */
    protected fun scheduleInternalSend(sendId: String, delayUs: Long, event: E, metadata: EventMetadata) {
        // The event it delivers is an internal one, which has no origin and no
        // sender (docs/adr/0090, section 2), so the entry names none, and a saved
        // state writes none for it (section 7).
        queueScheduledSend(sendId, delayUs, event, metadata, ScheduledRoute.InternalQueue)
    }

    /**
     * §scxml-6.2.4 + §scxml-6.4: schedule a delayed send to invocation
     * [invokeId]. Whether that invocation is running is judged when the entry
     * comes due; if it is not, [unreachable] — this machine's
     * `error.communication` — is raised with the send id (§scxml-C-1).
     */
    protected fun scheduleChildSend(
        sendId: String,
        delayUs: Long,
        invokeId: String,
        eventName: String,
        eventData: String,
        unreachable: E
    ) {
        queueScheduledSend(
            sendId, delayUs, null, EventMetadata.EMPTY,
            ScheduledRoute.Invocation(invokeId, eventName, eventData, unreachable)
        )
    }

    // --- Invoke Support (§scxml-6.4) ---

    /**
     * §scxml-6.4: Completion signal for invoke monitoring.
     * Completes when this state machine reaches a top-level final state.
     * Reset on [stop] for stop/start reuse.
     */
    var completion: CompletableDeferred<Unit> = CompletableDeferred()
        private set

    /**
     * §scxml-6.4: Callback for child SMs to send events to parent.
     * Set by parent when starting an invoked child SM.
     * Called from generated code when child executes send target="#_parent".
     * Parameters: (eventName: String, eventData: String)
     */
    @Volatile
    var onSendToParent: ((String, String) -> Unit)? = null
        internal set

    /**
     * The id of the session that invoked this one, given by the parent where it
     * wires this child ([wireChild]) beside [onSendToParent]; `null` for a session
     * a host started. What a `<send>` to the parent's published location is
     * recognised by ([isParentSession]).
     */
    @Volatile
    private var parentSessionId: String? = null

    /** Active invoked child sessions, keyed by invoke ID. */
    private data class InvokeEntry(
        val child: StateMachineEngine<*, *>,
        val monitorJob: Job,
        val autoforward: Boolean,
        val finalizeScript: String = "",
        val onComplete: (() -> Unit)? = null,
        /** The id the start was made under (`<state>.<start>.<invoke>`), which a saved child carries. */
        val generatedInvokeId: String = "",
        /** The document the child runs, which a saved child carries (docs/adr/0045). */
        val document: String = "",
    )
    private val activeInvokes = mutableMapOf<String, InvokeEntry>()

    // --- Deferred Invoke Support (§scxml-6.4) ---

    /**
     * §scxml-6.4: Pending invoke to be executed at macrostep end.
     *
     * Invokes are deferred during state entry and only executed at macrostep end.
     * This ensures that invokes in states entered-then-exited during a macrostep
     * are cancelled and never executed (e.g., test 422).
     */
    private data class PendingInvoke<S>(
        val invokeId: String,
        val state: S,
        val executor: () -> Unit
    )
    private val pendingInvokes = mutableListOf<PendingInvoke<S>>()

    /**
     * §scxml-6.4: Defer an invoke for execution at macrostep end.
     *
     * Called from generated onEntry code instead of startInvoke directly.
     * The executor lambda captures the full invoke setup (child creation,
     * param passing, startInvoke call).
     */
    protected fun deferInvoke(state: S, invokeId: String, executor: () -> Unit) {
        pendingInvokes.add(PendingInvoke(invokeId, state, executor))
    }

    /**
     * §scxml-6.4: Cancel pending invokes for a state being exited.
     *
     * Called from generated onExit code. Removes any deferred invokes
     * for states that were entered but exited before macrostep end.
     */
    protected fun cancelPendingInvokesForState(state: S) {
        pendingInvokes.removeAll { it.state == state }
    }

    /**
     * §scxml-6.4: Execute all pending invokes at macrostep end.
     *
     * Only invokes in states that are still active (entered and not exited
     * during the macrostep) are executed. Called after drainEventlessAndInternal().
     */
    private fun executePendingInvokes() {
        startDeferredInvokes()
        // The host-run invocations a restore re-armed start here too: where an
        // invocation the document entered would have started, before the
        // external queue is touched (SCE Accepted Subset §2.15).
        startRestoredHostInvokes()
    }

    /**
     * Start the child sessions entering a state deferred, which is all a restore
     * runs at once: a host registers the invokers its host-run invocations need
     * after restoring, so those start with the first macrostep
     * ([executePendingInvokes]).
     */
    private fun startDeferredInvokes() {
        if (pendingInvokes.isEmpty()) return
        val toExecute = pendingInvokes.toList()
        pendingInvokes.clear()
        for (pending in toExecute) {
            pending.executor()
        }
    }

    /**
     * §scxml-6.4: Start an invoked child state machine.
     *
     * @param invokeId Invoke session identifier
     * @param child Child state machine instance
     * @param autoforward Forward parent events to child
     * @param doneEvent Event to send when child completes (done.invoke)
     */
    /**
     * §scxml-6.4: hand [child], before it starts, the values this machine's
     * `<invoke>` evaluated for it: every `<param>` and `namelist` name it
     * evaluated, whether or not the child declares it (docs/adr/0098, decision
     * 1). Which of them the child takes is the child's own answer, from its
     * top-level `<datamodel>`, given where its start declares each `<data>`
     * ([declareHandedValue]); this machine does not filter them.
     *
     * Each value was copied out of this machine's session where it was
     * evaluated ([carriedOut]), so the child is handed the value whole,
     * structure included, and not a handle into a session it cannot read.
     * Called by generated code between the child's construction and
     * [startInvoke].
     *
     * @param child Child state machine instance
     * @param params Each name the `<invoke>` evaluated, with its value
     */
    protected fun setInvokeParams(child: StateMachineEngine<*, *>, params: Map<String, Any?>) {
        child.pendingInvokeParams = params
    }

    /**
     * §scxml-6.4: the values the invoke that started this session handed it,
     * by name, as [setInvokeParams] gave them; empty for a session no invoke
     * started, and once the start they were handed for has declared its
     * datamodel.
     *
     * They are the arguments of the invoke's start of this machine, not of
     * every start a host may make of the same object: the start that takes them
     * ([declareDatamodelOfStart]) clears them, so a later start (a [stop], then
     * [initialize]) declares each top-level `<data>` from its own value, as the
     * Swift and Python children do.
     */
    private var pendingInvokeParams: Map<String, Any?> = emptyMap()

    /**
     * Declare the top-level `<data>` [id] with the value the invoke that
     * started this session handed it under [id], in place of the `<data>`'s own
     * (docs/adr/0098, decision 2; the handed values are [setInvokeParams]'s).
     *
     * The generated start asks this of each top-level `<data>` of its document,
     * in document order, before the `<data>`'s own value, and of no other name:
     * a state's `<data>`, early- or late-bound, never takes a handed value, and
     * a handed name no top-level `<data>` has is never read here, so it is not
     * added to the datamodel. Which names those are was known when the machine
     * was generated; nothing asks the session what it already holds.
     *
     * @return whether a value was handed under [id]. When one was, the `<data>`'s
     *   own `expr`, `src` or content is not evaluated: it raises nothing and has
     *   no effect. A value the session cannot hold is the error of that
     *   `<data>`'s initialization, as [declareDatamodel] reports one: [failed]
     *   is raised, and the `<data>` is left empty.
     *
     * §scxml-5.3: a value the environment supplies that is not a legal data
     * value raises error.execution AND leaves an empty `<data>` of that id in
     * the datamodel. So the `<data>` is declared empty (undefined) before it is
     * given the handed value, and a refused value leaves it exactly that. The
     * name is then the session's whether or not the value was held: an engine
     * that resolves names before it evaluates (the Lua engine's ECMAScript
     * frontend refuses an expression naming what its session never declared)
     * answers `typeof refusable === 'undefined' ? 'unbound' : refusable` with
     * `'unbound'`, as an engine that resolves on evaluation does.
     */
    protected fun declareHandedValue(engine: ScxmlScriptEngine, sid: String, id: String, failed: E): Boolean {
        if (!pendingInvokeParams.containsKey(id)) return false
        try {
            engine.setVariable(sid, id, null)
            engine.setVariable(sid, id, pendingInvokeParams[id])
        } catch (_: Exception) {
            raisePlatformError(failed, ErrorReason.DATA_INIT_FAILED, "<data id='$id'> could not take the value its invoke handed it")
        }
        return true
    }

    /**
     * [value], which this machine's engine evaluated, as a copy that has left
     * the engine: a value on its way into an event, or one another session can
     * be given and holds as its own (docs/adr/0098, decision 3). A child never
     * shares an object with this machine, so a change either makes to it is not
     * seen by the other, whichever engine both run on.
     *
     * Generated code calls it where it evaluates a `<param>` or reads a name of
     * a `namelist`, inside that expression's own `try`: a value that does not
     * leave is an expression that failed (docs/adr/0246, D2), and the text
     * written of it later, outside every `try`, is written of a value that did.
     *
     *  - A value the engine keeps inside itself ([EngineHeldValue], as QuickJS
     *    keeps an object) is a handle into this machine's session, which a
     *    child's session refuses: it is copied out as the engine serialises it
     *    to JSON ([EngineHeldValue.toJson]), structure included.
     *  - An object or array the engine hands back as a map or a list is copied
     *    member by member, in its order. Rhino's own objects and arrays are
     *    both a JavaScript value of this session and a `Map` or a `List`, so
     *    without the copy a Rhino child would be handed the object this machine
     *    holds; Lua's tables already arrive converted, and are copied alike.
     *  - A number read from JSON is the `Long` its digits are, or else the
     *    `Double`; a text is a `String` (Rhino joins strings lazily into a
     *    `CharSequence` that is not one).
     *
     * Anything else (null, a boolean, a number, a function) is handed as it is.
     *
     * @throws ScriptEngineException when the value nests past [Json.MAX_DEPTH],
     *   which one that holds itself does, or its engine will not write it.
     */
    protected fun carriedOut(value: Any?): Any? = copiedOut(value, 0)

    /** [carriedOut] of a value that stands in [standsIn] containers of the one that leaves. */
    private fun copiedOut(value: Any?, standsIn: Int): Any? = when (value) {
        is EngineHeldValue -> copiedOut(readBack(value, standsIn), standsIn)
        is Json.Number -> value.text.toLongOrNull() ?: value.text.toDouble()
        is CharSequence -> value.toString()
        is Map<*, *> -> {
            val inside = oneDeeper(standsIn)
            value.entries.associate { (key, member) -> key.toString() to copiedOut(member, inside) }
        }
        is List<*> -> {
            val inside = oneDeeper(standsIn)
            value.map { copiedOut(it, inside) }
        }
        else -> value
    }

    /**
     * [json], which a script engine wrote of a value that leaves it, held to the
     * depth [carriedOut] holds a value to.
     */
    protected fun carriedOutJson(json: String): String {
        if (Json.nestsTooDeep(json)) throw ScriptEngineException(VALUE_NESTS_TOO_DEEP)
        return json
    }

    /** How many containers a member stands in, whose own stands in [standsIn] of the value that leaves. */
    private fun oneDeeper(standsIn: Int): Int {
        if (standsIn >= Json.MAX_DEPTH) throw ScriptEngineException(VALUE_NESTS_TOO_DEEP)
        return standsIn + 1
    }

    /**
     * What the engine that keeps [value] writes of it, read back where it stands
     * in [standsIn] containers of the value that leaves.
     */
    private fun readBack(value: EngineHeldValue, standsIn: Int): Any? = try {
        Json.parseInside(value.toJson(), standsIn)
    } catch (tooDeep: Json.Error.TooDeep) {
        throw ScriptEngineException(VALUE_NESTS_TOO_DEEP, tooDeep)
    }

    /**
     * docs/adr/0045: give [child], a session this machine has just built to
     * start under [generatedInvokeId], its id: this session's id and the id of
     * the start, `<parent>.<invokeid>`, so a child's id comes from the tree
     * alone and is the text every backend writes.
     *
     * Called where the child is built, before anything else reaches it: the
     * id is the child's from then on, so a script session it opens — to take
     * an argument, to declare its datamodel, to run — is named by it, and no
     * session id drawn by the process can stand in its place. [startInvoke]
     * refuses a child that was not given its id this way.
     *
     * @return [child], so a construction can be written as one expression.
     * @throws IllegalStateException for a child whose script session is already
     *   open: it is named by an id the tree does not derive (codegen invariant).
     */
    protected fun <C : StateMachineEngine<*, *>> adoptChild(child: C, generatedInvokeId: String): C {
        check(child.scriptSessionId == null) {
            "the child to start under '$generatedInvokeId' opened its script session " +
                "'${child.scriptSessionId}' before it was given its id (codegen invariant)"
        }
        child.assignedSessionId = "$sessionIdentity.$generatedInvokeId"
        // docs/adr/0150, D6: nothing is drawn for a child; it is of its root's
        // incarnation.
        child.assignedIncarnation = incarnation
        return child
    }

    /**
     * §scxml-6.4: Start an invoked child state machine.
     *
     * @param invokeId Static invoke element ID — used for activeInvokes key, done.invoke metadata, cancelInvoke
     * @param child Child state machine instance, given its id by [adoptChild] where it was built
     * @param autoforward Forward parent events to child
     * @param doneEvent Event to send when child completes (done.invoke)
     * @param finalizeScript §scxml-6.5: Script to execute before child events are processed
     * @param generatedInvokeId Runtime-generated ID (stateid.platformid.index) — used for child-to-parent event metadata
     * @param childDocument The stem of the document the child was loaded from, empty for a child
     *   written inline: what this machine's factory of children's routers is asked with
     *   ([registerChildMeshRouters])
     * @param savedDocument The name of the document the child runs, which a saved
     *   state records for it and a restore resumes it from (docs/adr/0045): the
     *   child's own name, written inline or not. [childDocument] unless given.
     * @param eventInvokeId What `_event.invokeid` is for an event the child sends
     *   its parent: the id the start was made under for an invoke that keeps it in
     *   an `idlocation` (W3C test 338), the document's own id otherwise (test 228),
     *   as the Rust backend names it. [generatedInvokeId] unless given.
     * @throws IllegalStateException for a child [adoptChild] did not give the
     *   id of this start (codegen invariant).
     *
     * A child whose start is refused because its script session cannot be
     * established is a failed invoke (docs/adr/0096, [refuseChildStart]): it
     * is not kept, this machine raises `error.execution`, and no `done.invoke`
     * is raised for it.
     */
    protected fun startInvoke(
        invokeId: String,
        child: StateMachineEngine<*, *>,
        autoforward: Boolean,
        doneEvent: E?,
        finalizeScript: String = "",
        generatedInvokeId: String = invokeId,
        childDocument: String = "",
        savedDocument: String = childDocument,
        eventInvokeId: String = generatedInvokeId,
    ) {
        // docs/adr/0045: the child's id is this session's and the id of the
        // start, given where the child was built ([adoptChild]); a child that
        // reached here without it would be named by whatever its process drew.
        val derived = "$sessionIdentity.$generatedInvokeId"
        check(child.assignedSessionId == derived) {
            "the child of '$invokeId' was not given the id '$derived' where it was built " +
                "(codegen invariant)"
        }
        // SCE_MESH.md, Child Sessions in Mesh: the child's router, asked of this
        // machine's factory and installed before the child initializes, since
        // its first `onEntry` may already send to a peer.
        startChildMesh(child, invokeId, childDocument)
        wireChild(invokeId, child, eventInvokeId)

        if (syncMode) {
            val onComplete = completionCallback(invokeId, child, doneEvent)

            // §scxml-6.4: the child's delayed sends are measured against the
            // same clock as ours. A child that read its own would start its
            // origin at construction time, so `<send delay="100ms">` on either
            // side of the boundary would mean two different absolute instants —
            // and on a host-owned clock the child would not move at all,
            // because the host advances the engine it holds, not the ones that
            // engine invoked.
            child.clock = clock
            enterTree(child)
            try {
                child.initialize()
            } catch (refused: ScriptSessionUnavailableException) {
                refuseChildStart(child, eventInvokeId, refused.failure)
                return
            }
            activeInvokes[invokeId] = InvokeEntry(
                child, Job(), autoforward, finalizeScript, onComplete, generatedInvokeId, savedDocument,
            )

            // C++ pattern: if child completed immediately, raise done.invoke
            if (child.isInFinalState) {
                onComplete?.invoke()
            }
            return
        }

        val scope = engineScope ?: return
        enterTree(child)
        try {
            child.start(scope)
        } catch (refused: ScriptSessionUnavailableException) {
            refuseChildStart(child, eventInvokeId, refused.failure)
            return
        }

        val monitorJob = scope.launch(Dispatchers.Default) {
            child.completion.await()
            if (doneEvent != null) {
                send(doneEvent, EventMetadata(
                    type = "platform",
                    invokeId = invokeId,
                    data = child.donedataAtFinal(),
                    name = arrivalNameOf(doneEvent, DONE_INVOKE_PREFIX + invokeId),
                ))
            }
        }

        activeInvokes[invokeId] = InvokeEntry(
            child, monitorJob, autoforward, finalizeScript, null, generatedInvokeId, savedDocument,
        )
    }

    /**
     * End the `<invoke>` named [invokedAs] without a child, because
     * the start of [child] was refused for [failure], its script session not
     * established (docs/adr/0096). The path a `src` or a `namelist` that cannot
     * be read takes: this machine keeps no child and raises `error.execution`,
     * whose data names the invoke and the step, on its internal queue, and no
     * `done.invoke` is raised for it. The child never ran, so nothing it sent
     * is delivered: it is cut off from this machine, it leaves the tree's
     * directory it entered for its start, and its Mesh router, installed before
     * the start, is told the session ended. A document that declares no
     * `error.execution` is told nothing, as for every other error event.
     *
     * [invokedAs] is the id `_event.invokeid` would have carried: the id the
     * start was made under for an invoke that keeps it in an `idlocation`, the
     * document's own id otherwise.
     */
    private fun refuseChildStart(child: StateMachineEngine<*, *>, invokedAs: String, failure: ScriptSessionFailure) {
        child.onSendToParent = null
        child.assignedSessionId?.let { tree.leave(it, child) }
        child.detachMesh()
        resolveEventByName("error.execution")?.let {
            raisePlatformError(it, ErrorReason.INVOKE_CHILD_INIT_FAILED, failure.childStartRefusal(invokedAs))
        }
    }

    /**
     * §scxml-6.4: route what [child], the session of the `<invoke>` [invokeId]
     * started under [generatedInvokeId], sends to `#_parent` into this machine's
     * queue, with the metadata the event carries (`_event.invokeid`, `origin`).
     * One body for a start and for a restore that resumes the child.
     */
    private fun wireChild(invokeId: String, child: StateMachineEngine<*, *>, eventInvokeId: String) {
        // docs/adr/0045: the tree's host invokers, handed on before the child's
        // invocations start at its first drive, so a resumed child's re-armed ones
        // find them, and a registration made later serves the child as well.
        child.sharedHostInvokers = sharedHostInvokers
        // ARCHITECTURE.md "Engine Threading", item 3: the tree's directory and its
        // one waker, handed on the same way, before the child's own children are
        // started or resumed, so they enter the same directory.
        child.tree = tree
        // The location this session publishes is a target the child reaches it
        // by, as `#_parent` is — the origin of what this session sends the child
        // (docs/adr/0090).
        child.parentSessionId = sessionIdentity
        // §scxml-6.4: Set up child->parent event routing with metadata
        child.onSendToParent = { eventName, eventData ->
            resolveArrivingEvent(eventName)?.let {
                // The SCXML processor writes the child's pair, and the child's
                // id beside it as the sender `<finalize>` finds the
                // invocation by (docs/adr/0090, section 2).
                val sent = EventMetadata.sentBy(child.sessionIdentity, data = eventData)
                send(it, sent.copy(
                    invokeId = eventInvokeId,
                    // §scxml-3.12.1 + §scxml-5.10: the child names the event, and
                    // its names are not this machine's, so one this document does
                    // not write reaches it as the event of the longest prefix it
                    // does, under the name the child sent.
                    name = arrivalNameOf(it, eventName),
                ))
            }
        }
    }

    /**
     * Enter [child], wired to this tree ([wireChild]), in the tree's directory
     * under the id it was given where it was built ([adoptChild]): from here an
     * input posted for it is posted to its inbox. Made by this owner when the
     * child starts or resumes, before the child's first macrostep, so nothing
     * posted for it waits anywhere else. It leaves when its inbox closes
     * ([closeInbox]).
     *
     * @throws IllegalStateException for a child given no id (codegen invariant).
     */
    private fun enterTree(child: StateMachineEngine<*, *>) {
        val id = checkNotNull(child.assignedSessionId) {
            "a child session is given its id where it is built, before it starts (codegen invariant)"
        }
        tree.enter(id, child)
    }

    /**
     * §scxml-5.5 + 6.3.1: what runs when the child of the `<invoke>` [invokeId]
     * ends, to lift its stashed `<donedata>` onto `done.invoke.<id>._event.data`
     * — mirrors the C++ AOT contract in tools/codegen/templates/invoke_methods.jinja2
     * (child->donedataAtFinal() + EventMetadataHelper::createDoneInvokeEvent).
     * Reading the field inside the closure (not at construction time) lets the
     * generated onEntry code stash after `activeInvokes[...]` is wired in. `null`
     * for an invoke whose document waits on no `done.invoke`.
     */
    private fun completionCallback(
        invokeId: String,
        child: StateMachineEngine<*, *>,
        doneEvent: E?,
    ): (() -> Unit)? {
        if (doneEvent == null) return null
        return {
            enqueueExternal(QueuedEvent(doneEvent, EventMetadata(
                type = "platform",
                invokeId = invokeId,
                data = child.donedataAtFinal(),
                // §scxml-5.10: the specific name, whichever descriptor
                // (`done.invoke.<id>`, `done.invoke`, `done`) it was matched
                // through.
                name = arrivalNameOf(doneEvent, DONE_INVOKE_PREFIX + invokeId),
            )))
        }
    }

    /**
     * §scxml-6.4: Cancel an invoked child state machine on state exit.
     */
    protected fun cancelInvoke(invokeId: String) {
        activeInvokes.remove(invokeId)?.let {
            // §scxml-6.4 cancel-drop semantics (test252): the child is cut off
            // from this machine BEFORE it is stopped, so a
            // `<onexit><send target="#_parent">` its exitInterpreter runs is
            // dropped rather than delivered by a session already cancelled.
            it.child.onSendToParent = null
            it.child.stop()
            it.monitorJob.cancel()
            // SCE_MESH.md, Child Sessions in Mesh: the session ended, after the
            // child stopped, so what it sent while stopping was handed over first.
            it.child.detachMesh()
        }
    }

    /**
     * §scxml-6.4: Send event to invoked child by invoke ID.
     * Uses string-based routing for type-erased cross-SM communication.
     *
     * [eventData] is the send's payload: a `<param>` or
     * namelist addressed to a child reaches its `_event.data` as it would a
     * local delivery's, rather than being dropped at the routing step.
     *
     * §scxml-C-1: returns whether the invocation was there to reach. One that
     * is not running cannot take the event, and the send that addressed it
     * reports error.communication rather than losing the message unseen. A
     * child at its final state has ended (§scxml-6.4) and counts as not
     * running, though its entry stays until the macrostep's cleanup.
     */
    protected fun sendToChild(invokeId: String, eventName: String, eventData: String = ""): Boolean {
        val entry = activeInvokes[invokeId] ?: return false
        val child = entry.child
        if (child.isInFinalState) return false
        handToChild(child, eventName, eventData)
        settleDeliveredChild(entry)
        return true
    }

    /**
     * Hand [child] what a `<send>` of this session addressed to it,
     * by name — the one identity two machines share — with the pair the SCXML
     * Event I/O Processor writes for this session and this session's id as the
     * sender (docs/adr/0090, section 2), so a reply the child sends to
     * `_event.origin` reaches this session ([isParentSession]).
     *
     * A send with no payload goes through the same door with empty data: one
     * place resolves the name and records the name the event arrived under
     * ([EventMetadata.name]), so the two deliveries cannot drift apart.
     */
    private fun handToChild(child: StateMachineEngine<*, *>, eventName: String, eventData: String) {
        val own = sessionIdentity.ifEmpty { null }
        child.sendByNameWithData(eventName, eventData, IoProcessors.scxmlOriginOf(own), own)
    }

    /**
     * §scxml-C-1: deliver an event addressed to a child's published location.
     *
     * Each invoked child owns a script session id, and that id is what the
     * child's `_ioprocessors` entry names, so a `<send>` whose target decodes to
     * one of them is addressed to that child rather than to this machine. A
     * `false` return means the address names no live child of ours and the event
     * takes the normal external path — the routing half of C.1 is what makes the
     * published location a usable target rather than a string that merely
     * compares equal.
     */
    protected fun deliverToChildSession(
        childSessionId: String,
        eventName: String,
        eventData: String = ""
    ): Boolean {
        if (!isChildSessionRunning(childSessionId)) return false
        for ((_, entry) in activeInvokes) {
            if (entry.child.sessionIdentity == childSessionId) {
                handToChild(entry.child, eventName, eventData)
                settleDeliveredChild(entry)
                return true
            }
        }
        return false
    }

    /**
     * §scxml-6.4 / C.1: type-erased injection carrying the send's payload, the
     * one by-name door of what another session of the tree ([handToChild]) or a
     * host-served act's reply ([performHostSend]) delivers. An addressed `<send>`
     * may carry a payload, and losing it would make the delivery arrive
     * stripped. [origin] and [sender] are what the delivering processor wrote
     * (docs/adr/0090, section 2).
     */
    internal fun sendByNameWithData(name: String, data: String, origin: EventOrigin?, sender: String?) {
        resolveArrivingEvent(name)?.let {
            send(it, EventMetadata(type = "external", data = data, origin = origin, sender = sender, name = arrivalNameOf(it, name)))
        }
    }

    /**
     * §scxml-C-2: Send event by name with metadata (public, for HTTP callbacks).
     *
     * Used by test harness (W3CHttpTestBase) to inject HTTP response events
     * back into the SM by string name. Resolves name to typed Event via
     * [resolveArrivingEvent] and dispatches with metadata.
     *
     * A host that names an event and nothing more raises an external event with
     * no origin (docs/adr/0090, section 3): no processor stamped it, so neither an
     * address nor the SCXML processor's type is filled in. A host that names the
     * party in its own terms passes [EventMetadata.origin]. A child the event is
     * forwarded to is handed an exact copy of it.
     *
     * An owner-thread operation as [send] is, and off the coroutine mode's loop
     * a post to [inbox] as [send] is.
     */
    fun sendEventByName(name: String, metadata: EventMetadata = EventMetadata.external()) {
        // §scxml-5.10: what this machine is told the event is called is a fact about
        // THIS machine's names, so the body records the name it arrived under here.
        raiseExternalByName(name, metadata, raisesOnOwner("sendEventByName"))
    }

    /**
     * The one body of every external raise by name, as [raiseExternal] is of one
     * by event: on the owner ([onOwner]) onto the external queue, off it into the
     * inbox.
     */
    private fun raiseExternalByName(name: String, metadata: EventMetadata, onOwner: Boolean) {
        // An arrival name the caller's metadata carries was matched against the
        // caller's names, and says nothing here ([sendEventByName]).
        resolveArrivingEvent(name)?.let { raiseExternal(it, metadata.copy(name = arrivalNameOf(it, name)), onOwner) }
    }

    // --- Event Data Helpers ---

    /**
     * §scxml-5.10: Build JSON object from evaluated param name/value pairs.
     *
     * Matches C++ EventDataHelper::buildJsonFromParams behavior.
     * Used by generated send/donedata code to construct _event.data payload.
     *
     * Every name and every text is spelled by [Json.quote], the runtime's one
     * JSON string writer. A param name is the author's, so it may hold a `"`
     * or a `\`; written raw, it made the payload not JSON at all, and a
     * receiver on any backend read no `_event.data` rather than a wrong one.
     *
     * The members come in the order every engine writes — ascending by
     * [Json.compareKeys], not the order the document declared its `<param>`s
     * in (ARCHITECTURE.md, "JSON Object Key Order"): the same `<send>` is the
     * same bytes on every backend, and a saved machine's request text reads
     * the same on each.
     */
    protected fun buildJsonFromParams(params: Map<String, Any?>): String {
        if (params.isEmpty()) return ""
        // Each param is a value of its own, judged where it was evaluated, and
        // the object that names them is none of its containers.
        return objectToJson(params, 0)
    }

    /**
     * An object as JSON text, its members in [Json.compareKeys] order, each of
     * which stands in [standsIn] containers of the value that is written.
     */
    private fun objectToJson(members: Map<*, *>, standsIn: Int): String = members.entries
        .map { (key, value) -> key.toString() to value }
        .sortedWith { left, right -> Json.compareKeys(left.first, right.first) }
        .joinToString(",", "{", "}") { (key, value) -> Json.quote(key) + ":" + jsonOf(value, standsIn) }

    /**
     * Record one `<send>` `<param>`, where a name may repeat.
     *
     * W3C's own test 178 sends two params of one name with different values and
     * requires BOTH pairs to be delivered; a map cannot hold one key twice, so
     * the second occurrence turns the entry into a list in document order.
     * Writing straight into the map — which every generated send used to do —
     * kept only the last value, silently. The wrapper class is what keeps that
     * distinct from a param whose OWN value is a list: appending to the value
     * would otherwise make `<param name="a" expr="[1,2]"/>` and two `a` params
     * indistinguishable.
     */
    protected class RepeatedParam(val values: MutableList<Any?>)

    protected fun putParam(params: MutableMap<String, Any?>, name: String, value: Any?) {
        val held = params[name]
        when {
            !params.containsKey(name) -> params[name] = value
            held is RepeatedParam -> held.values.add(value)
            else -> params[name] = RepeatedParam(mutableListOf(held, value))
        }
    }

    /**
     * A value an expression gave, as the JSON text that leaves with it.
     *
     * @throws ScriptEngineException when the value nests past [Json.MAX_DEPTH],
     *   which one that holds itself does, or its engine will not write it
     *   (docs/adr/0246, D2). A value [carriedOut] is neither.
     */
    protected fun valueToJson(value: Any?): String = jsonOf(value, 0)

    /** [valueToJson] of a value that stands in [standsIn] containers of the one that leaves. */
    private fun jsonOf(value: Any?, standsIn: Int): String = when (value) {
        null -> "null"
        // The engine says what the value is; the order of its members is the
        // runtime's to say, so the text is read back and written again.
        is EngineHeldValue -> Json.writeCanonical(readBack(value, standsIn))
        is Boolean -> value.toString()
        // A whole-number type is its digits, which no double can carry past
        // 2^53; a float is spelled as ECMAScript spells it, and JSON has no
        // spelling for one that is not finite (ARCHITECTURE.md, "JSON Number
        // Text").
        is Long, is Int, is Short, is Byte -> value.toString()
        is Number -> {
            val d = value.toDouble()
            if (d.isFinite()) Json.numberText(d) else "null"
        }
        is String -> Json.quote(value)
        is Map<*, *> -> objectToJson(value, oneDeeper(standsIn))
        // The list is the send's and not the document's: each of its values
        // was judged as the `<param>` it is.
        is RepeatedParam -> {
            val items = value.values.joinToString(",") { jsonOf(it, standsIn) }
            "[$items]"
        }
        is List<*> -> {
            val inside = oneDeeper(standsIn)
            val items = value.joinToString(",") { jsonOf(it, inside) }
            "[$items]"
        }
        is Array<*> -> {
            val inside = oneDeeper(standsIn)
            val items = value.joinToString(",") { jsonOf(it, inside) }
            "[$items]"
        }
        else -> Json.quote(value.toString())
    }

    /**
     * §scxml-C-2: a value as the text a form-encoded param carries.
     *
     * The BasicHTTP Event I/O Processor sends each `<param>` as one
     * `name=value` pair, so the value crosses as text and the receiving end
     * hands that text to `_event.data`; no script engine reads it at either
     * end. [valueToJson] is the neighbour for a structured payload — it would
     * wrap a string in quotes that are not part of it — and an engine literal
     * is the other, which would put the sender's language on the wire.
     *
     * What this replaced was a bare `toString()`, which is the *platform's*
     * spelling: Rhino hands back a Double for every number, so a document
     * that sent `5` put `5.0` on the wire while the C++ channel sent `5` for
     * the same document. The rendering here is ECMAScript's `String(value)`,
     * with absence empty (§scxml-C-1) and a structured value as JSON —
     * matching C++ `ScriptResultUtils::resultToString` arm for arm.
     */
    protected fun valueToWireString(value: Any?): String = when (value) {
        null -> ""
        is Boolean -> value.toString()
        is Long, is Int, is Short, is Byte -> value.toString()
        is Number -> Json.numberText(value.toDouble())
        // Already text: quoting it would deliver characters the document
        // never wrote.
        is String -> value
        is Map<*, *>, is List<*>, is Array<*>, is RepeatedParam, is EngineHeldValue -> valueToJson(value)
        else -> value.toString()
    }

    /**
     * §scxml-6.4: Resolve event name string to Event object.
     * Override in generated code for cross-SM event routing.
     */
    protected open fun resolveEventByName(name: String): E? = null

    /**
     * §scxml-3.12.1: the event an event that arrives BY NAME is delivered as.
     *
     * An event arrives by name from outside the document — a child's
     * autoforward, a host — so the names it can arrive under are open, while
     * the generated hierarchy holds only the names the document writes. A
     * transition's descriptor matches an event by whole tokens: `request`
     * matches `request.new` whether or not the document writes `request.new`.
     * Every descriptor that matches an arriving name is a token prefix of it,
     * so is one of the document's names, so is a prefix of the LONGEST of those
     * — which therefore matches exactly what the arriving name would. That is
     * the event this answers: the name itself when the document writes it, else
     * the longest token prefix of it the document does, else the wildcard
     * member — the one `event="*"` stands for, which the exact table keeps under
     * the name `*` (no document can write that as an event's name) — when the
     * document has such a transition, else `null`: no transition the document
     * has could match it.
     *
     * [resolveEventByName] stays the exact table the generated code writes; the
     * rule is written once, here, for every place a name crosses into the
     * machine. The Rust twin is `StatePolicy::resolve_event_by_name`.
     */
    protected fun resolveArrivingEvent(name: String): E? {
        var candidate = name
        while (true) {
            resolveEventByName(candidate)?.let { return it }
            val at = candidate.lastIndexOf('.')
            if (at < 0) return resolveEventByName("*")
            candidate = candidate.substring(0, at)
        }
    }

    /**
     * §scxml-5.10: what [EventMetadata.name] is for an event that arrived as
     * [name] and was delivered as [event]: empty when [event] is the document's
     * own event for it, so an event the document raises or sends carries no copy of
     * a name its member already holds, and [name] when [resolveArrivingEvent] had
     * to cut it back to a shorter one.
     */
    protected fun arrivalNameOf(event: E, name: String): String =
        if (resolveEventByName(name) == event) "" else name

    /**
     * §scxml-6.4: Resolve Event object to event name string.
     * Reverse of [resolveEventByName]. Override in generated code.
     * Used by autoforward to convert typed parent events to string names
     * for type-erased child routing.
     */
    protected open fun eventNameOf(event: E): String? = null

    // --- Finalize Support (§scxml-6.5) ---

    /**
     * §scxml-6.5: Execute finalize for events from invoked children.
     *
     * Finalize runs BEFORE the event is processed, with _event set to the child's event.
     * This allows finalize to update parent datamodel variables based on event data
     * before transition guards are evaluated.
     *
     * Matches C++ executeFinalizeForChildEvent() behavior.
     */
    private fun executeFinalizeForChildEvent(event: E) {
        val metadata = currentEventMetadata
        // The invocation an event came from is found by the session that sent it,
        // which the processor that delivered it from that session names
        // (docs/adr/0090, section 1): an event a host or a Mesh peer that is no
        // session of ours delivered has an origin and no sender, and never runs a
        // `<finalize>`.
        val sender = metadata.sender ?: return
        // A `<finalize>` is script text, so a run of it needs an engine and nothing
        // else does. A machine of `datamodel="sce-static"` has no engine and no
        // `<finalize>` (SCE Accepted Subset §2.15), and its invoked children's
        // events name their sender all the same: such an event has nothing to
        // run, which is not a broken codegen invariant.
        if (activeInvokes.values.none { it.finalizeScript.isNotEmpty() }) return

        val engine = scriptEngine ?: error("scriptEngine is required for executeFinalizeForChildEvent (codegen invariant: state machine has active invokes ⇒ needs_script_engine == true)")
        val sid = scriptSessionId ?: error("scriptSessionId is established by the start (codegen invariant)")

        for ((_, entry) in activeInvokes) {
            if (entry.finalizeScript.isNotEmpty() &&
                entry.child.sessionIdentity == sender) {
                // §scxml-6.5: Set _event before finalize execution
                // §scxml-5.10: under the name the child sent it.
                val eventName = metadata.name.ifEmpty { eventNameOf(event) ?: "" }
                engine.setCurrentEvent(
                    sid,
                    SetCurrentEventArgs(
                        name = eventName,
                        data = metadata.data,
                        type = metadata.type,
                        sendId = metadata.sendId,
                        // The pair the processor wrote, as the document reads
                        // it everywhere else (docs/adr/0090).
                        origin = metadata.origin?.address ?: "",
                        originType = metadata.origin?.processor ?: "",
                        invokeId = metadata.invokeId
                    )
                )
                // §scxml-6.5: Execute finalize script
                try {
                    engine.executeScript(sid, entry.finalizeScript)
                } catch (_: Exception) {
                    // Finalize errors are silently ignored per spec
                }
                return
            }
        }
    }

    // --- Microstep Processing ---

    /**
     * The rest of a coroutine-mode macrostep once whatever started it has run:
     * an external event taken by [processNextExternalEvent], or a scheduled act
     * performed by [awaitNextExternalEvent]. One body for both, because a
     * macrostep an act starts is a macrostep like any other, and the same
     * steps the synchronous loop runs after either ([runMainEventLoop]).
     */
    private fun finishMacrostep() {
        completeMacrostep()
        macrostepSettled()
        // §scxml-6.5: Clean up completed invokes (deferred from monitor coroutine)
        cleanupCompletedInvokes()
    }

    /**
     * The coroutine loop's wait: the next external event, or — whichever comes
     * first — the deadline of the earliest scheduled act, which is then
     * performed here. `null` once the channel is closed or the machine has
     * reached a final state.
     *
     * §scxml-6.2.4 + §scxml-6.4: a delayed host-served send and a host-run
     * invocation's deadline live in [scheduledSends] in this mode too, and the
     * loop used to wait on the channel alone — so neither ever happened: the
     * send was never performed and the deadline never expired, with nothing
     * to say so. Performing them on this coroutine keeps them on the one
     * thread every other macrostep of this mode runs on.
     *
     * A plain delayed send is such an entry too ([scheduleSend]), and what it
     * delivers is an event of the external queue: when one comes due it is
     * handed to the caller, one at a time, because the macrostep an earlier send
     * starts may `<cancel>` a later one that has not been taken yet.
     *
     * The channel it waits on is the inbox (docs/adr/0084): what another thread
     * posted is applied at the top of each pass, at the macrostep boundary and
     * before the external queue is consulted ([drainInbox]), and the input the
     * wait itself received is applied first, being the oldest.
     */
    @OptIn(ExperimentalCoroutinesApi::class)
    private suspend fun awaitNextExternalEvent(): QueuedEvent<E>? {
        val running = currentCoroutineContext()
        while (true) {
            // Each stretch between two suspensions runs under [macrostepLock]: what
            // it reads and takes is what [stop] clears, and [stop] runs on another
            // thread. The suspensions themselves — the yield and the wait — are
            // outside it, so a host that stops this engine waits for a macrostep
            // and never for a deadline.
            var ended = false
            // The head of the external queue once what was posted has joined it:
            // a due send promoted below, an event the last macrostep queued, or one
            // a post carried.
            val next = underMacrostepLock(running) {
                ended = isInFinalState
                // What other threads posted since the last boundary. A run that
                // has ended applied what was posted before it ended when its
                // final state closed the inbox ([closeInbox]), so it finds none.
                drainInbox()
                if (ended) null else externalEventQueue.removeFirstOrNull()
            }
            if (ended) return null
            if (next != null) return next
            // A loop that never suspends cannot be cancelled by [stop], and one
            // whose sends re-arm themselves at the same instant never suspends.
            yield()
            val due = underMacrostepLock(running) { scheduledSends.firstOrNull()?.fireTimeUs }
            val inboxChannel = eventChannel
            val received: ChannelResult<InboxInput<E>>? = if (due == null) {
                inboxChannel.receiveCatching()
            } else {
                val waitUs = due - clock.elapsedUs()
                // A select rather than a receive under a timeout: a receive that
                // the timeout cancels after it took an input loses that input,
                // and an input here may be a host-run invocation's ending. A
                // select takes the input or times out, never both. The timeout
                // counts whole milliseconds, so the wait is rounded up to one:
                // the loop wakes with the deadline passed, never before it.
                if (waitUs > 0) {
                    select<ChannelResult<InboxInput<E>>?> {
                        inboxChannel.onReceiveCatching { it }
                        onTimeout(usToMsCeil(waitUs)) { null }
                    }
                } else {
                    null
                }
            }
            if (received != null) {
                // Closed: the run has ended or the engine was stopped.
                val input = received.getOrNull() ?: return null
                // The oldest input of the inbox: the first of a drain, which then
                // takes what was posted after it, in order ([drainInbox]).
                underMacrostepLock(running) { drainInbox(first = input) }
                continue
            }
            underMacrostepLock(running) {
                val opened = beginTurn()
                try {
                    while (!isInFinalState && promoteNextDueSend()) {
                        // A plain send queued its event: it is the caller's to take.
                        if (externalEventQueue.isNotEmpty()) break
                        // An act is not an event taken off the external queue, so
                        // the microstep ceiling stays where it was, as it does when
                        // [tick] performs one ([processNextExternalEvent]).
                        finishMacrostep()
                    }
                } finally {
                    endTurn(opened)
                }
            }
        }
    }

    /**
     * §scxml-6.5: Remove completed invoke entries from activeInvokes.
     *
     * Cleanup is deferred from the monitor coroutine to the parent's microstep
     * thread so that finalize can access the InvokeEntry (including its
     * finalizeScript) before it is removed.
     */
    private fun cleanupCompletedInvokes() {
        if (activeInvokes.isEmpty()) return
        val ended = activeInvokes.filterValues { it.child.isInFinalState }
        for ((invokeId, entry) in ended) {
            activeInvokes.remove(invokeId)
            // SCE_MESH.md, Child Sessions in Mesh: the session ended in its
            // final state; its router is told so.
            entry.child.detachMesh()
        }
    }

    /**
     * Flush pending final state flag to the observable [isInFinalState].
     *
     * Called after initial configuration and at stable points to ensure
     * final state is visible even when no transitions fired.
     */
    /**
     * A run starts: where an earlier run ended no longer answers for this one
     * (§scxml-D-enterStates records it afresh), and neither does its
     * datamodel — §scxml-D-interpret initialises it anew, in the session the
     * start established in place of the one an ended run left readable
     * ([establishScriptSessionForStart]).
     *
     * Nor does anything the ended run left waiting (docs/adr/0132): the events
     * its internal queue still held and the delayed sends it armed are that
     * run's own, and a new run is delivered none of them. A run that ended in
     * a top-level `<final>` with events raised leaves them there; [stop]
     * empties both, but a run that ended is started again without one. The
     * macrostep the start begins has its whole budget, nothing of it stopped,
     * and no error chain under way. The counts of macrosteps stopped at the
     * budget and of the errors refused are the engine's over its life and are
     * kept. Called before the datamodel is declared
     * ([enterInitialConfiguration]), as Appendix D's interpret makes the queues
     * before it initialises the datamodel: the `error.execution` a failing
     * `<data>` raises there is the new run's own, which it takes.
     */
    private fun beginRun() {
        isInFinalState = false
        terminalState = null
        lateBoundStates.clear()
        internalEventQueue.clear()
        scheduledSends.clear()
        macrostepTruncated = false
        macrostepMicrostepsTaken = 0
        errorCascadeDepth = 0
    }

    /**
     * §scxml-5.3.3 and §scxml-D-enterStates, late binding: the states whose `<data>` this run
     * has already bound — `s.isFirstEntry` is false for exactly these. Cleared
     * when a run starts ([beginRun]); seeded from the configuration [enterAt]
     * restores.
     */
    private val lateBoundStates: MutableSet<S> = HashSet()

    /**
     * Appendix D's `s.isFirstEntry`, taken (§scxml-D-enterStates): true exactly
     * once per run for [state] — the entry on which a late-binding document
     * binds that state's `<data>` — and false on every entry after it. The
     * generated entry code asks this rather than keeping its own flag, so the
     * rule is written once for every machine.
     */
    protected fun claimLateBindingFirstEntry(state: S): Boolean = lateBoundStates.add(state)

    /**
     * Appendix D's exitInterpreter (§scxml-D-exitInterpreter): exit every
     * state still in the configuration, innermost first, each as exitStates
     * exits one — its onexit, then its invocations cancelled, then it leaves
     * the configuration.
     *
     * Reached two ways, the two the procedure names: the run entered a
     * top-level `<final>` ([flushPendingFinalState]), or the host stops a run
     * that has not ended ([stop]). The configuration it leaves is empty, so a
     * second call exits nothing.
     */
    private fun exitInterpreter() {
        val configurationBeforeExit = configuration.toList()
        // docs/adr/0115, D4: the step whose microstep ended the run is over
        // before the exit that follows it, and the exit is a step of the run
        // once, while the run holds a configuration. A call after it, which
        // exits nothing, is no step of Appendix D.
        traceEnd()
        if (configurationBeforeExit.isNotEmpty()) traceBegin(TraceStepKind.STOP, null)
        // `configuration.toList().sort(exitOrder)` — reverse document order.
        for (state in configurationBeforeExit.sortedByDescending { documentOrderOf(it) }) {
            run.exitState(state, configurationBeforeExit)
        }
        traceEnd()
    }

    private fun flushPendingFinalState() {
        if (pendingFinalState) {
            pendingFinalState = false

            // W3C SCXML Appendix D: reaching a top-level <final> ends the
            // machine, so this is its last macrostep boundary — and the last
            // moment the configuration still holds the state it ended in.
            // The exit below empties it, as the interpreter's exit does, so
            // the host is shown the machine here or never sees where it
            // stopped. Published before [isInFinalState] is set, which is
            // what then stops [macrostepSettled] publishing the emptied one.
            onMacrostepComplete(macrostepTruncated)
            terminalState = _currentState.value
            isInFinalState = true

            // §scxml-D-exitInterpreter: exit what is left before notifying the
            // parent, so child-to-parent events (e.g., test236 SubFinal
            // onexit) arrive before done.invoke. A top-level <final> is entered
            // by a transition whose domain is the <scxml> element, which
            // exited everything else, so this exits the final alone.
            exitInterpreter()

            // The main event loop has ended with the run, so what its external
            // queue still holds is never dequeued: counted here, where both
            // driving modes end it, before [completion] tells anyone the run is
            // over. The coroutine mode's loop used to leave it for [stop] to
            // count, so a host reading the count of a run that had ended found
            // none. An event that arrives from here on is counted at the door
            // ([raiseExternal]).
            recordUnseenExternalEvents()

            // §scxml-6.4: Notify invoke monitors that this SM completed
            if (!completion.isCompleted) completion.complete(Unit)
            // §scxml-3.7: close the inbox, which ends the coroutine mode's loop.
            // After reaching final state, no further input is taken; what was
            // posted before is applied by the close, after the exit above.
            closeInbox()
        }
    }

    /**
     * Publish a macrostep this engine stopped short, from whichever branch of
     * Appendix D's inner loop ran out of budget.
     *
     * One function, two callers, for the reason the budget is one number: a
     * host reads a macrostep that did not reach a stable configuration, and
     * the branch it died in is a detail of the document, not of the contract.
     * Two copies of this would be two chances for one of them to stop setting
     * the flag that keeps the same chain from being handed a second budget —
     * which is exactly what the internal branch did here until 2026-08-20,
     * where it neither counted nor flagged and simply broke.
     */
    private fun recordTruncatedMacrostep(state: S) {
        truncatedMacrostepCount++
        lastTruncatedMacrostep = state
        macrostepTruncated = true
    }

    /**
     * This machine as Appendix D's procedures drive it: its document through
     * the generated tables, its configuration and what each `<history>`
     * recorded from here, and what exiting a state, running a transition's
     * content and entering a state DO through the generated actions.
     *
     * The only writer of [configuration] and [historyValues] besides [enterAt]
     * and [stop]: a state is added as it is entered and removed as it is
     * exited, and a history records as its parent is exited.
     */
    private val run: Run<S, HistoryId, E> = object : Run<S, HistoryId, E> {
        override fun parentOf(state: S): S? = this@StateMachineEngine.parentOf(state)

        override fun isCompound(state: S): Boolean = isCompoundState(state)

        override fun isParallel(state: S): Boolean = isParallelState(state)

        override fun isFinal(state: S): Boolean = isFinalState(state)

        override fun childStates(state: S): List<S> = childStatesOf(state)

        override fun initialTargets(state: S): List<EntryTarget<S, HistoryId>> = initialTargetsOf(state)

        override fun historyParent(history: HistoryId): S = historyParentOf(history)

        override fun historyValue(history: HistoryId): List<S>? = historyValues[history]

        override fun historyDefaultTargets(history: HistoryId): List<EntryTarget<S, HistoryId>> =
            historyDefaultTargetsOf(history)

        override fun documentOrder(state: S): Int = documentOrderOf(state)

        override fun configuration(): List<S> = this@StateMachineEngine.configuration.toList()

        override fun firstEnabledTransition(state: S, event: E?): EnabledTransition<S, HistoryId>? =
            this@StateMachineEngine.firstEnabledTransition(state, event)

        override fun exitState(state: S, configurationBeforeExit: List<S>) {
            // §scxml-D-exitStates: every history of the state records from the
            // configuration as it stood before the microstep's first exit.
            for ((history, deep) in historiesOf(state)) {
                historyValues[history] = Microstep.recordedHistory(this, state, deep, configurationBeforeExit)
            }
            // §scxml-D-exitStates: onexit and cancelInvoke (both in the
            // generated `onExit`) run while the state is still in the
            // configuration, so `In(state)` inside its own handler is true;
            // configuration.delete(s) is the last step.
            //
            // docs/adr/0115, D4: the step being told exits it, in this order.
            if (trace.isOpen) trace.exited(stateIdOf(state))
            onExit(state)
            this@StateMachineEngine.configuration.remove(state)
        }

        override fun takeTransition(transition: EnabledTransition<S, HistoryId>) {
            this@StateMachineEngine.takeTransition(transition.source, transition.transitionIndex)
        }

        override fun executeTransitionContent(transition: EnabledTransition<S, HistoryId>) {
            this@StateMachineEngine.executeTransitionContent(transition.source, transition.transitionIndex)
        }

        override fun enterState(state: S, isDefaultEntry: Boolean) {
            this@StateMachineEngine.configuration.add(state)
            // docs/adr/0115, D4: the step being told enters it, in this order.
            if (trace.isOpen) trace.entered(stateIdOf(state))
            onEntry(state, isDefaultEntry)
        }

        override fun executeHistoryDefaultContent(history: HistoryId) {
            this@StateMachineEngine.executeHistoryDefaultContent(history)
        }
    }

    /**
     * W3C SCXML Appendix D: select the transitions [event] enables — the
     * eventless ones for `null` — and take them as one microstep.
     *
     * @return whether a transition was selected. For an event that is the
     *   §scxml-3.1.2 question the external dequeue counts discards by.
     */
    private fun takeEvent(event: E?): Boolean {
        if (event != null) bindCurrentEvent(event)
        val transitions = Microstep.selectTransitions(run, event)
        if (transitions.isEmpty()) return false
        microstep(transitions, event)
        return true
    }

    /**
     * §scxml-D-microstepProcedure over [transitions], then what a host is
     * shown of it: [currentState], the final state if one was entered, and a
     * [TransitionRecord] per transition that moved the machine.
     */
    private fun microstep(transitions: List<EnabledTransition<S, HistoryId>>, event: E?) {
        // docs/adr/0089: the selected set, before the first exit, each
        // transition once and in selection order, as the Python engine tells it.
        transitionObserver?.let { observer ->
            for (transition in transitions) {
                observer(TransitionTaken(transition.source, transition.transitionIndex))
            }
        }
        // docs/adr/0115, D4: the rows the step being told takes, in selection
        // order, by the same pairs the transition observer is told.
        if (trace.isOpen) {
            for (transition in transitions) {
                trace.fired(stateIdOf(transition.source), transition.transitionIndex)
            }
        }
        Microstep.microstep(run, transitions)
        settleCurrentState()
        // §scxml-3.7 + 6.4: Single path for final state + invoke completion
        flushPendingFinalState()
        if (event != null) {
            for (transition in transitions) {
                if (transition.isTargetless) continue
                _transitions.tryEmit(
                    TransitionRecord(
                        source = transition.source,
                        event = event,
                        target = _currentState.value,
                        timestamp = nextTimestamp()
                    )
                )
            }
        }
    }

    /**
     * Point [currentState] at the last atomic state of the configuration in
     * document order — the leaf the machine descended to, which for a machine
     * without `<parallel>` regions is THE active leaf.
     *
     * Left where it was when the configuration holds no atomic state, which
     * is only before the machine has entered anything.
     */
    private fun settleCurrentState() {
        configuration
            .filter { !isCompoundState(it) && !isParallelState(it) }
            .maxByOrNull { documentOrderOf(it) }
            ?.let { _currentState.value = it }
    }

    /**
     * §scxml-D-mainEventLoop's inner loop: drain eventless transitions and
     * internal events.
     *
     * Repeats until no more eventless transitions are enabled and the
     * internal event queue is empty. This implements the inner loop of
     * the W3C macrostep algorithm.
     *
     * §scxml-3.4: the eventless transitions of every region are selected
     * together by [Microstep.selectTransitions] and taken as one microstep, so
     * the regions of a `<parallel>` move simultaneously, conflicts removed as
     * for any other selection.
     */
    private fun drainEventlessAndInternal() {
        if (macrostepTruncated) {
            // This macrostep was already stopped at the ceiling. Re-entering
            // the drain would hand the same chain a second budget, which is
            // the runaway the ceiling exists to refuse.
            return
        }
        // Microsteps taken, not loop turns: the turn that finds nothing
        // enabled is how a macrostep ends, and counting it would spend the
        // budget on the proof that no budget was needed. One count for both
        // branches, on [macrostepMicrostepsTaken], because the macrostep is
        // one — see [MAX_MACROSTEP_MICROSTEPS] for what separate budgets let
        // through.
        while (!isInFinalState) {
            // W3C SCXML Appendix D: eventless transitions take priority over
            // the internal queue — §scxml-D-selectEventlessTransitions.
            val eventless = Microstep.selectTransitions(run, null)
            if (eventless.isNotEmpty()) {
                if (macrostepMicrostepsTaken == maxMicrostepsPerMacrostep) {
                    // The chain is still going one microstep past the budget,
                    // so this is the case the specification calls a macrostep
                    // that cannot end. Refuse the microstep rather than take it,
                    // and publish the refusal: the configuration left behind
                    // is not a stable one and only this counter says so.
                    recordTruncatedMacrostep(eventless[0].source)
                    break
                }
                // docs/adr/0115, D4: a microstep on eventless transitions is a step.
                traceBegin(TraceStepKind.EVENTLESS, null)
                microstep(eventless, null)
                traceEnd()
                macrostepMicrostepsTaken++
                continue
            }

            // §scxml-3.12.1: Internal events next
            if (internalEventQueue.isNotEmpty()) {
                if (macrostepMicrostepsTaken == maxMicrostepsPerMacrostep) {
                    // Work is still queued one microstep past the budget, so
                    // this is the case the specification calls a macrostep
                    // that cannot end. Refuse the microstep rather than take
                    // it: the event stays on the queue, which is where the
                    // next macrostep will find it, and the count says the
                    // configuration a host reads now is not a stable one.
                    //
                    // Until 2026-08-20 this branch broke here and said
                    // nothing, which is the same signal as never returning to
                    // the host that has to read it.
                    recordTruncatedMacrostep(_currentState.value)
                    break
                }
                // The door binds it, or the `error.execution` taken in its
                // place; a delivery refused with nothing to take in its place
                // took no microstep and moved nothing (docs/adr/0086, section
                // 4.2).
                val taken = bindTypedPayload(internalEventQueue.removeFirst()) ?: continue
                // §scxml-3.12.2: the processor raises `error.*` into this
                // queue and the clause says they "are ignored if no transition
                // is found that matches them". Ignoring them is the clause;
                // staying silent about it is not, and [answerInternal] counts
                // one no transition matched.
                //
                // docs/adr/0115, D4: the event taken off the internal queue is a
                // step, with the microstep it selects or none.
                traceBegin(TraceStepKind.INTERNAL, taken.event)
                answerInternal(taken.event)
                traceEnd()
                continue
            }

            // Stable: no eventless transitions, no internal events. The chain
            // — refused or merely finished — is over with the queue: a machine
            // whose next macrostep starts a new one starts it from zero, and
            // the count of what was refused stays where the host reads it.
            errorCascadeDepth = 0
            break
        }
    }

    /**
     * Begin a step of the run's trace (docs/adr/0115, D4), which took [event]
     * when it is an event step, named by the name `_event.name` holds while it
     * is taken: the name it arrived under when a door resolved it to a shorter
     * member ([EventMetadata.name]), else its member's own. Nothing when no
     * trace port is set.
     */
    private fun traceBegin(kind: TraceStepKind, event: E?) {
        if (!trace.isSet) return
        trace.begin(
            kind,
            event?.let { currentEventMetadata.name.ifEmpty { eventNameOf(it) ?: "" } },
            // docs/adr/0156, D17: the data the delivery carried, of an event
            // whose data the model gives a type.
            event?.takeIf { tracesEventData(it) }?.let { saidData(currentEventMetadata.data) },
        )
    }

    /**
     * The step being traced is over: tell the trace port it, with the
     * configuration it left in document order, or, for a stop, the top-level
     * `<final>` the run ended in. Nothing when no step is being told.
     */
    private fun traceEnd() {
        if (!trace.isOpen) return
        // docs/adr/0156, D17: the variables the step left, in the saved form.
        val datamodel = traceDatamodel()
        if (trace.isStop) {
            trace.end(emptyList(), terminalState?.let { stateIdOf(it) }, datamodel)
        } else {
            trace.end(configuration.sortedBy { documentOrderOf(it) }.map { stateIdOf(it) }, null, datamodel)
        }
    }

    /**
     * Select for [event], bound as `_event`, taken off the internal queue or
     * taken by a door in a refused delivery's place, take the microstep it
     * selects, and count what became of it.
     */
    private fun answerInternal(event: E) {
        // An error event no transition matches is ignored, and counted:
        // [discardedExternalEvents] deliberately stops at the external
        // queue because an unmatched `<raise>` has both ends inside the
        // document — but the sender of an error event is this engine, so that
        // reasoning does not reach it. The host never wrote the document,
        // cannot see the failure in the configuration, and is the only party
        // able to act on it.
        //
        // The dispatch runs first and unconditionally: it is what processes
        // every internal event, and folding it into the condition below would
        // skip it for everything that is not an error. The drain and the
        // error a door takes in an external delivery's place are its only
        // callers, so unlike the external count there is one site, not two.
        // An error raised from here on is raised *by an error handler*, which
        // is the one situation the engine cannot leave to the document: the
        // handler that failed is the same one that will answer the failure.
        // The flag is what [enqueueInternal] reads to tell that apart from a
        // first failure, and it is cleared before anything else can run so a
        // chain cannot be attributed to the wrong event.
        val name = eventNameOf(event)
        val isError = name != null && isErrorEvent(name)
        // The chain is not ended by the drain doing something else. An earlier
        // draft reset the depth on every non-error event, which reads as the
        // careful choice and is the opposite: a handler that raises its own
        // event before failing — a document that logs, then fails, which is
        // most of them — leaves the queue alternating `tick, error, tick,
        // error…`, and each `tick` put the ceiling back out of reach. The count
        // needs no such guard, because it only ever rises while an error
        // handler is running.
        handlingErrorEvent = isError
        val selected = takeEvent(event)
        handlingErrorEvent = false
        if (selected) {
            // Appendix D: the loop turn that selects nothing takes no
            // microstep, so it spends no budget. Only a turn that answered the
            // event moved the machine, and only those are what a ceiling on
            // microsteps can be counted in.
            macrostepMicrostepsTaken++
        }
        if (!selected && isError) {
            unhandledErrorEventCount++
            lastUnhandledErrorEvent = event
        }
    }

    /**
     * §scxml-6.4.1: Forward external event to all autoforward child sessions.
     *
     * Matches C++ AOT StaticExecutionEngine::raiseExternal() which forwards
     * all events without platform event filtering. Child's resolveEventByName
     * silently ignores unrecognized events (e.g., done.invoke).
     */
    private fun autoForwardEvent(event: E, metadata: EventMetadata) {
        if (activeInvokes.isEmpty()) return

        // §scxml-5.10: under the name the event arrived under, which is the member's
        // own unless a door cut a longer one back to it.
        val eventName = metadata.name.ifEmpty { eventNameOf(event) ?: return }

        for ((_, entry) in activeInvokes) {
            if (entry.autoforward) {
                // §scxml-6.4 requires an exact copy of the event to reach
                // the child, so the parent's `_event` fields travel with the
                // name: the name is the only identity the two machines share
                // (the child's Event type is unrelated). `typedPayload` is
                // dropped deliberately — it is bound to the parent's own event
                // type and the child re-hydrates from `data`.
                entry.child.sendEventByName(eventName, metadata.copy(typedPayload = null))
            }
        }
    }

    /**
     * Monotonic sequence counter for transition ordering.
     *
     * KMP commonMain does not have System.nanoTime();
     * a monotonic counter is sufficient for transition ordering.
     * Platform-specific implementations can override with real timestamps.
     */
    private var sequenceCounter = 0L
    private fun nextTimestamp(): Long = sequenceCounter++
}
