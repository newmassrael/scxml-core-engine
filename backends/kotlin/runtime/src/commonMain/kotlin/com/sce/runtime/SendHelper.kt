// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.runtime

/**
 * The run-time judgements a `<send>` makes about the values its own arguments
 * evaluated to (§scxml-6.2, §scxml-C-1).
 *
 * Port of the C++ `SendHelper` (`sce/include/common/SendHelper.h`), whose Rust
 * and Go ports are `helpers::send` and `runtime/send.go`. A generated send
 * reads these rather than spelling the rules inline, so a `typeexpr` or a
 * `targetexpr` is judged by the same rule on every backend.
 */
object SendHelper {
    /**
     * Whether this platform delivers through [sendType] (§scxml-6.2): the
     * SCXML Event I/O Processor, named or defaulted, and the Basic HTTP one.
     * A type outside the set is the same error as a type that could not be
     * evaluated.
     */
    fun isSupportedSendType(sendType: String): Boolean =
        sendType.isEmpty() ||
            sendType == IoProcessors.SCXML_PROCESSOR ||
            sendType == IoProcessors.BASIC_HTTP_PROCESSOR

    /**
     * Whether [target] is one this processor cannot address (§scxml-6.2,
     * W3C test194): a target that opens with `!`.
     */
    fun isInvalidTarget(target: String): Boolean = target.startsWith("!")

    /**
     * Whether [target] names no session at all (§scxml-C-1, W3C tests 496 and
     * 521): the empty string, or the text of an undefined value. Such a send
     * raises error.communication.
     */
    fun isUnreachableTarget(target: String): Boolean = target.isEmpty() || target == "undefined"

    /**
     * The peer a `<send target>` names, when it names one: `#` followed by at
     * least one character, where `#_` stays reserved for the targets
     * §scxml-6.2.4 defines (`#_internal`, `#_parent`, ...).
     *
     * The Kotlin copy of C++ `SendHelper::isMeshTarget`; every copy reads
     * `tests/mesh/mesh_target_cases.json`, so a target one of them routes over
     * Mesh is one they all do. The Kotlin Mesh router reuses it.
     */
    fun meshPeer(target: String): String? =
        target.removePrefix("#").takeIf { target.startsWith("#") && it.isNotEmpty() && !it.startsWith("_") }

    /** Whether a `<send target>` names a Mesh peer (see [meshPeer]). */
    fun isMeshTarget(target: String): Boolean = meshPeer(target) != null

    /**
     * Where a `<send>` to the SCXML Event I/O Processor goes, read from its
     * target value (§scxml-6.2.4, §scxml-C-1).
     *
     * The table C++ `SendHelper::classifyTarget` holds, and every channel's: a
     * `target` written in the document and a `targetexpr` evaluated at run
     * time are the same value and go to the same place, sent at once or after
     * a delay.
     */
    sealed interface SendTarget {
        /** The sending session's own external queue. */
        data object SelfExternal : SendTarget
        /** `#_internal`: the sending session's internal queue. */
        data object Internal : SendTarget
        /** `#_parent`: the session that invoked this one. */
        data object Parent : SendTarget
        /** A session named by `#_scxml_<id>` or by its published location. */
        data class Session(val sessionId: String) : SendTarget
        /** `#_<invokeid>`: an invocation of the sending session. */
        data class Invocation(val invokeId: String) : SendTarget
        /** `#<name>`: a machine an SCE Mesh deployment binds. */
        data object Mesh : SendTarget
        /** A value naming no session: error.communication (§scxml-C-1). */
        data object Unreachable : SendTarget
        /**
         * A value this processor cannot address — `bogus`, `!invalid`, or a
         * URI of any scheme but its own locations, an http(s) URL included,
         * which only a BasicHTTP send reaches: error.execution (§scxml-6.2.4).
         */
        data object Unsupported : SendTarget
    }

    /**
     * Read a target that names a session by its id, for [classifyTarget], or
     * `null` for a value that is neither spelling of one.
     *
     * A session has two spellings of its address: `#_scxml_<id>`, the id as
     * written, and the location it publishes, `sce://scxml/<id>`, the id
     * percent-encoded ([IoProcessors.scxmlLocation]), whose escapes are read as
     * the octets RFC 3986 makes them; those octets are an id only when they are
     * UTF-8. The sender's own id, and the empty id of `#_scxml_`, is
     * [SendTarget.SelfExternal]; a location whose id is empty or is not UTF-8
     * names no session and is [SendTarget.Unreachable]; any other id is a
     * [SendTarget.Session], which the engine reaches only when it is the
     * sender's parent or a running child. The one reading of a session address
     * on this runtime: [classifyTarget] takes it for every target value,
     * written or computed. `tests/send_target/session_target_cases.json` holds
     * the cases every lane's reader is held to.
     */
    fun classifySessionTarget(target: String, ownSessionId: String): SendTarget? {
        if (target.startsWith("#_scxml_")) {
            val sessionId = target.removePrefix("#_scxml_")
            return if (sessionId.isEmpty() || sessionId == ownSessionId) SendTarget.SelfExternal
            else SendTarget.Session(sessionId)
        }
        if (!target.startsWith(IoProcessors.SCXML_LOCATION_PREFIX)) return null
        val located = IoProcessors.sessionIdFromScxmlLocation(target)
        return when (located) {
            "" -> SendTarget.Unreachable
            ownSessionId -> SendTarget.SelfExternal
            else -> SendTarget.Session(located)
        }
    }

    /**
     * Classify [target] (§scxml-6.2.4, §scxml-C-1). A URI of another scheme —
     * C++'s `Uri` and `Http`, which its Interpreter's target factory may serve
     * — is [SendTarget.Unsupported] here, as it is for every generated machine.
     */
    fun classifyTarget(target: String, ownSessionId: String): SendTarget {
        if (isUnreachableTarget(target)) return SendTarget.Unreachable
        if (isInvalidTarget(target)) return SendTarget.Unsupported
        if (target == "#_internal") return SendTarget.Internal
        if (target == "#_parent") return SendTarget.Parent
        classifySessionTarget(target, ownSessionId)?.let { return it }
        if (target.startsWith("#_")) return SendTarget.Invocation(target.removePrefix("#_"))
        if (isMeshTarget(target)) return SendTarget.Mesh
        return SendTarget.Unsupported
    }

    /**
     * A `<send>` delay, read as the CSS2 time §scxml-6.2 names, in
     * microseconds — or `null` when the text is not a time, a bare number
     * included, so the caller raises the argument error rather than choosing
     * a wait.
     *
     * The grammar is ARCHITECTURE.md's "Durations (Single Source of Truth)":
     * surrounding ASCII whitespace aside, a non-negative number (digits with
     * an optional fraction of at least one digit, or a leading `.` and
     * digits; no sign, no exponent) followed directly by `ms` or `s`, either
     * case. The microseconds are computed in exact decimal, never through a
     * `Double`, and never exceed [Long.MAX_VALUE]: a delay is held at the
     * precision its text states, and a digit past the microsecond that is not
     * zero rounds it up to the next one, since a delayed event is delivered no
     * earlier than its delay. `tests/durations/css2_time.json` holds the cases
     * every engine is measured against.
     */
    fun parseDelayUs(text: String): Long? {
        val s = text.trim { it == ' ' || it == '\t' || it == '\n' || it == '\r' || it == '\u000C' || it == '\u000B' }
        val number: String
        val scale: Long
        when {
            s.length >= 2 && s.endsWith("ms", ignoreCase = true) -> { number = s.dropLast(2); scale = 1_000L }
            s.length >= 1 && s.endsWith("s", ignoreCase = true) -> { number = s.dropLast(1); scale = 1_000_000L }
            else -> return null
        }
        val point = number.indexOf('.')
        val whole = if (point < 0) number else number.substring(0, point)
        val fraction = if (point < 0) null else number.substring(point + 1)
        val allDigits = { part: String -> part.all { it in '0'..'9' } }
        // A number is digits, digits "." digits, or "." digits: the fraction is
        // never empty, and there is at least one digit somewhere.
        if (!allDigits(whole) || (fraction != null && (fraction.isEmpty() || !allDigits(fraction)))) return null
        if (whole.isEmpty() && fraction == null) return null
        var us = 0L
        for (c in whole) {
            val digit = (c - '0').toLong()
            if (us > (Long.MAX_VALUE - digit) / 10) return null
            us = us * 10 + digit
        }
        if (us > Long.MAX_VALUE / scale) return null
        us *= scale
        // The fraction digits that name whole microseconds count; any other
        // that is not zero leaves a part of one, which rounds the delay up.
        var place = scale / 10
        var part = false
        for (c in fraction.orEmpty()) {
            if (place == 0L) {
                part = part || c != '0'
                continue
            }
            val add = (c - '0').toLong() * place
            if (us > Long.MAX_VALUE - add) return null
            us += add
            place /= 10
        }
        if (part) {
            if (us == Long.MAX_VALUE) return null
            us += 1
        }
        return us
    }
}
