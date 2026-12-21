// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.hostfeatures

import com.sce.runtime.AnswerSchema
import com.sce.runtime.Incarnation

/** Every operation type of the standard host features, in the order the specification lists them. */
val TYPES: List<String> = listOf(
    "sce-host-clock-now",
    "sce-host-clock-zone",
    "sce-host-kv-get",
    "sce-host-kv-put",
    "sce-host-kv-put-if",
    "sce-host-kv-delete",
    "sce-host-kv-next-key",
    "sce-host-notify-permission",
    "sce-host-notify-request-permission",
    "sce-host-notify-post",
    "sce-host-notify-cancel",
    "sce-host-http-fetch",
    MODEL_GENERATE,
)

/** What a host answers a start with. */
sealed class Outcome {
    /**
     * A completion: [data] is the result record, as the JSON a completion carries. A
     * failure is such a record whose `error` is a code of the operation's closed set.
     */
    data class Done(val data: String) : Outcome()

    /** A host that would not start the operation; [data] is the reason, as the JSON `error.execution` carries. */
    data class Refuse(val data: String) : Outcome()

    /** A host that has started the operation and answers later, or never. */
    object Hold : Outcome()
}

/**
 * The identity of a host-run invocation (docs/SCE_HOST_FEATURES.md, section 1,
 * "Identity"): the session that started it, the incarnation of that session's
 * root, the `<invoke>`'s id, and which start of that `<invoke>` in that session
 * it is. A restore starts a running invocation again under the identity it had,
 * so two starts with one identity are one operation asked twice.
 *
 * @property incarnation the incarnation of the session's root (docs/adr/0150,
 *   D6): drawn when the root was created, kept by a restore and drawn anew for a
 *   session made again under the same id. `null` for a session restored from a
 *   saved state that held none, which keeps the identity it was started under.
 */
data class Invocation(val sessionId: String, val id: String, val start: Long, val incarnation: Incarnation? = null)

/**
 * A start the host was given: the operation, the invocation's id and the
 * request's parameters, with the rest of the invocation's identity: the session
 * that started it and which start of its `<invoke>` it is.
 */
data class Start(
    val operation: String,
    val id: String,
    val params: Map<String, String>,
    val sessionId: String = "",
    val number: Long = 0,
)

/** The refusal the specification gives an argument the operation does not accept. */
internal const val INVALID_ARGUMENT = """{"reason":"invalid_argument"}"""

/**
 * The standard host features' semantics, over a clock and a transport.
 *
 * It is told the start of an operation (its type and the request's text parameters)
 * and answers with an [Outcome]. It knows no engine, so the same object serves a
 * generated machine through [serve], a test, or another embedding. Time comes from a
 * [ClockSource] and the network from a [Transport], both the embedding's to supply.
 */
class ReferenceHost(internal val clock: ClockSource, internal val transport: Transport) {
    internal val store = Store()
    internal val notifications = Notifications()

    /** Failures to inject: the operation type to the code it fails with. */
    private var faults: Map<String, String> = emptyMap()

    /** The invocations started and not yet answered, by id. */
    internal val held = mutableListOf<String>()
    private val cancelledIds = mutableListOf<String>()

    /** The highest monotonic reading answered, which no answer goes below. */
    internal var monotonicFloor: Long? = null
    private var starts = mutableListOf<Start>()

    /** Where a generation's text comes from: a scripted provider until the embedding gives another. */
    internal var provider: ModelProvider = ScriptedProvider()

    /** The machine's table of answer schemas, which a generation's `answer_schema` is resolved through. */
    internal var answerSchemas: List<AnswerSchema> = emptyList()

    /** The numbers of the named bounds an exchange is judged by: the library's until the embedding gives its build's. */
    internal var bounds: NamedBounds = NamedBounds()

    /**
     * Judge an exchange by [bounds] from here on: the numbers the build of the machine this host
     * serves gave the records' named bounds, which the machine declares as its `<Machine>Limits`
     * (docs/adr/0150, D1). A request past one is refused and a response past one fails
     * `response_too_large`.
     */
    fun setNamedBounds(bounds: NamedBounds) {
        this.bounds = bounds
    }

    /** Generate texts with [provider] from here on. */
    fun setModelProvider(provider: ModelProvider) {
        this.provider = provider
    }

    /**
     * Resolve a generation's `answer_schema` through [schemas], the table of the machine
     * this host serves (its generated `<Machine>AnswerSchemas.all`). A request that names
     * an id the table does not hold is refused.
     */
    fun setAnswerSchemas(schemas: List<AnswerSchema>) {
        answerSchemas = schemas.toList()
    }

    /** Inject failures: each operation type named fails with the code it maps to, once the request has been accepted. */
    fun setFaults(faults: Map<String, String>) {
        this.faults = faults
    }

    /** Bound the store to [keys] keys; a write of a new key past it fails `quota_exceeded`. */
    fun setQuota(keys: Int) {
        store.quota = keys
    }

    /** The notification permission, as the platform says it: `granted`, `denied` or `undetermined`. */
    fun setPermission(state: String) {
        notifications.permission = state
    }

    /** What the user chooses when asked: `granted`, `denied`, or `none` for a host with no user to ask. */
    fun setUserDecision(decision: String) {
        notifications.userDecision = decision
    }

    /** The store's keys and values, in key order. */
    fun storeEntries(): List<Pair<String, String>> = store.entries()

    /** The ids of the waiting notifications, in the order posted. */
    fun waiting(): List<String> = notifications.waiting.map { it.id }

    /** The ids of the shown notifications, in the order posted. */
    fun shown(): List<String> = notifications.shown.map { it.id }

    /** The invocations the host was told to stop, in the order told. */
    fun cancelled(): List<String> = cancelledIds.toList()

    /** The starts the host was given since this was last called, oldest first. */
    fun takeStarts(): List<Start> {
        val taken = starts
        starts = mutableListOf()
        return taken
    }

    /**
     * The first result of each put-if, by the identity of its invocation: what a
     * repeat of that identity is answered with (docs/adr/0107, D4).
     */
    private val firstResults = mutableMapOf<Invocation, Outcome>()

    /**
     * Start the operation of [invocation] with [params].
     *
     * `null` for a type that is not one of the standard host features: the host serves
     * none of it. Otherwise the arguments are judged first (a refusal starts nothing),
     * then a failure the embedding injected, then the operation itself.
     *
     * A put-if whose invocation was answered before is answered with that first
     * result, a failure included, and changes nothing: the engine starts a running
     * invocation again under the same identity when it restores a state saved before
     * the answer was taken (docs/adr/0107, D4), and the write it asked for was made
     * once.
     */
    fun start(operation: String, invocation: Invocation, params: Map<String, String>): Outcome? =
        begin(operation, invocation, params, restarted = false)

    /**
     * [start] for the start a restore makes of an invocation that was running when its
     * session was saved (`restarted`, SCE Accepted Subset §2.15): the same invocation
     * asked a second time, which the process that saved the session may already have
     * carried out. An exchange of `sce-host-http-fetch` whose method is `POST` or
     * `PATCH` is not sent again and completes `outcome_unknown`; every other start is
     * answered as [start] answers it (docs/adr/0150, D6).
     */
    fun restart(operation: String, invocation: Invocation, params: Map<String, String>): Outcome? =
        begin(operation, invocation, params, restarted = true)

    /** A start, as [start] and [restart] describe it, [restarted] by a restore or not. */
    private fun begin(
        operation: String,
        invocation: Invocation,
        params: Map<String, String>,
        restarted: Boolean,
    ): Outcome? {
        if (operation !in TYPES) return null
        starts.add(Start(operation, invocation.id, params.toMap(), invocation.sessionId, invocation.start))
        val keepsFirst = operation == "sce-host-kv-put-if"
        if (keepsFirst) firstResults[invocation]?.let { return it }
        val outcome = perform(operation, invocation.id, params, restarted)
        if (keepsFirst && outcome is Outcome.Done) firstResults[invocation] = outcome
        return outcome
    }

    /** The operation itself, as [start] describes it, for a start that is not a repeat. */
    private fun perform(operation: String, id: String, params: Map<String, String>, restarted: Boolean): Outcome {
        fun argument(name: String): String = params[name] ?: ""
        val refused = when (operation) {
            "sce-host-kv-get", "sce-host-kv-delete", "sce-host-kv-put" -> !validKey(argument("key"))
            "sce-host-kv-put-if" -> !validKey(argument("key")) || !validVersion(argument("expected_version"))
            "sce-host-notify-post", "sce-host-notify-cancel" -> argument("id").isEmpty()
            "sce-host-http-fetch" ->
                !acceptable(argument("method"), argument("url"), argument("headers"), argument("body"), bounds)
            MODEL_GENERATE -> judgeGeneration(answerSchemas, params) == null
            else -> false
        }
        if (refused) return Outcome.Refuse(INVALID_ARGUMENT)
        faults[operation]?.let { return failure(operation, it) }
        return when (operation) {
            "sce-host-clock-now" -> clockNow()
            "sce-host-clock-zone" -> clockZone()
            "sce-host-kv-get" -> kvGet(argument("key"))
            "sce-host-kv-put" -> kvPut(argument("key"), argument("value"))
            "sce-host-kv-put-if" -> kvPutIf(argument("key"), argument("value"), argument("expected_version"))
            "sce-host-kv-delete" -> kvDelete(argument("key"))
            "sce-host-kv-next-key" -> kvNextKey(argument("after"), argument("prefix"))
            "sce-host-notify-permission" -> notifyPermission()
            "sce-host-notify-request-permission" -> notifyRequestPermission()
            "sce-host-notify-post" ->
                notifyPost(argument("id"), argument("title"), argument("body"), argument("at_ms"))
            "sce-host-notify-cancel" -> notifyCancel(argument("id"))
            MODEL_GENERATE -> modelGenerate(id, params)
            else ->
                httpFetch(id, argument("method"), argument("url"), argument("headers"), argument("body"), restarted)
        }
    }

    /**
     * The host is told to stop invocation [id], because its state exited or its deadline
     * passed. What it held for it is dropped.
     */
    fun cancel(id: String) {
        held.removeAll { it == id }
        cancelledIds.add(id)
    }
}

/** A JSON string: quotes, backslashes and control characters escaped, the rest as it is. */
internal fun jsonString(text: String): String {
    val out = StringBuilder("\"")
    for (c in text) {
        when {
            c == '"' -> out.append("\\\"")
            c == '\\' -> out.append("\\\\")
            c == '\n' -> out.append("\\n")
            c == '\r' -> out.append("\\r")
            c == '\t' -> out.append("\\t")
            c < ' ' -> out.append("\\u").append(c.code.toString(16).padStart(4, '0'))
            else -> out.append(c)
        }
    }
    return out.append('"').toString()
}

private fun json(fields: List<Pair<String, Any>>): String =
    fields.joinToString(",", "{", "}") { (name, value) ->
        val written = if (value is String) jsonString(value) else value.toString()
        "${jsonString(name)}:$written"
    }

/**
 * A result record as the JSON a completion carries, its `error` empty. A 64-bit integer
 * is written as the text of its digits, as a payload's reader takes it.
 */
internal fun record(vararg fields: Pair<String, Any>): Outcome =
    Outcome.Done(json(listOf<Pair<String, Any>>("error" to "") + fields))

/**
 * The failure [code] of [operation]: its result record with the fields at their zero and
 * `error` the code, so a machine reads the failure as a typed field.
 */
internal fun failure(operation: String, code: String): Outcome {
    val zero: List<Pair<String, Any>> = when (operation) {
        "sce-host-clock-now" -> listOf("utc_ms" to "0", "monotonic_ms" to "0")
        "sce-host-clock-zone" -> listOf("zone_id" to "", "utc_offset_s" to 0)
        "sce-host-kv-get" -> listOf("found" to false, "value" to "", "version" to "0")
        "sce-host-kv-put" -> listOf("replaced" to false)
        "sce-host-kv-put-if" -> listOf("written" to false, "version" to "0")
        "sce-host-kv-delete", "sce-host-notify-cancel" -> listOf("existed" to false)
        "sce-host-kv-next-key" -> listOf("found" to false, "key" to "")
        "sce-host-notify-permission", "sce-host-notify-request-permission" -> listOf("state" to "")
        "sce-host-notify-post" -> listOf("status" to "")
        "sce-host-http-fetch" -> listOf("status" to 0, "headers" to "", "body" to "")
        MODEL_GENERATE -> listOf(
            "text" to "",
            "constrained" to false,
            "model" to "",
            "prompt_tokens" to 0,
            "answer_tokens" to 0,
            "finish" to "",
        )
        else -> error("`$operation` is not a standard host operation")
    }
    return Outcome.Done(json(zero + ("error" to code)))
}
