// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Kotlin Runtime — Script engine interface for ECMAScript evaluation

package com.sce.runtime

/**
 * Platform-agnostic interface for ECMAScript evaluation in SCXML state machines.
 *
 * §scxml-B-1: ECMAScript datamodel support. Provides session-scoped
 * expression evaluation, variable management, and event metadata access.
 *
 * Implementations:
 *   - JVM tests: Rhino (javax.script JSR-223)
 *   - Android/AAOS production: QuickJS via JNI/NDK
 *
 * Each state machine instance creates its own session via [createSession],
 * sharing the same engine instance for memory efficiency.
 */
interface ScxmlScriptEngine {

    /**
     * Create a new evaluation session for a state machine instance.
     *
     * Each session has its own variable scope (datamodel).
     * Must be called before any evaluation methods.
     *
     * Loads the engine's shared library into the new session (the ECMAScript
     * semantics, the JSON builtins and the DOM read surface, where the engine
     * carries them as chunks of its own). A creation that fails keeps no
     * session: a chunk that does not load throws
     * [ScriptLibraryNotLoadedException], any other failure an exception of its
     * own, and either refuses the start that asked for the session
     * (docs/adr/0096).
     *
     * @param sessionId Unique session identifier (typically hashCode-based)
     * @throws ScriptLibraryNotLoadedException when a library chunk does not load
     */
    fun createSession(sessionId: String)

    /**
     * Destroy a session and release its resources.
     *
     * Called from [StateMachineEngine.stop] during cleanup.
     *
     * @param sessionId Session to destroy
     */
    fun destroySession(sessionId: String)

    /**
     * §scxml-5.10: Initialize system variables (_sessionid, _name, _ioprocessors).
     *
     * Must be called after [createSession] and before any expression evaluation.
     *
     * The descriptors arrive fully resolved from [IoProcessors.build]. An
     * implementation files each one under its name with its location and
     * invents neither, so `_ioprocessors` reads identically whichever engine
     * backs the session.
     *
     * A session the engine does not hold is a failure, not a call to ignore:
     * a bind that binds nothing would start a machine with no system variables
     * (docs/adr/0096).
     *
     * @param sessionId Active session
     * @param machineName SCXML document name attribute
     * @param ioProcessors Entries to publish in `_ioprocessors`
     * @throws ScriptEngineException when [sessionId] names no session of this
     *   engine, or a variable cannot be bound
     */
    fun setupSystemVariables(
        sessionId: String,
        machineName: String,
        ioProcessors: List<IoProcessorDescriptor> = IoProcessors.build(sessionId),
    )

    /**
     * §scxml-5.9: Evaluate a guard condition expression.
     *
     * Returns the boolean result of the expression. On evaluation failure,
     * throws an exception (caller is responsible for raising error.execution).
     *
     * §scxml-B-2-3: the result is the expression's effective boolean value,
     * ECMAScript's ToBoolean of whatever it computes, not a test that it
     * computed `true`: `undefined`, `null`, `0`, `-0`, `NaN` and the empty string
     * are false, and every other value, an object included, is true.
     *
     * @param sessionId Active session
     * @param expr ECMAScript boolean expression (e.g., "Var1 == 1")
     * @return Boolean result of the expression
     * @throws ScriptEngineException on evaluation failure
     */
    fun evaluateCondition(sessionId: String, expr: String): Boolean

    /**
     * §scxml-5.3: Evaluate an expression and return the result.
     *
     * Used for variable initialization, param expr evaluation, etc.
     *
     * @param sessionId Active session
     * @param expr ECMAScript expression
     * @return Evaluation result (may be null for "undefined")
     * @throws ScriptEngineException on evaluation failure
     */
    fun evaluateExpr(sessionId: String, expr: String): Any?

    /**
     * §scxml-5.8: Execute a script block.
     *
     * Used for <script> elements and global scripts at document load time.
     *
     * @param sessionId Active session
     * @param script ECMAScript code to execute
     * @throws ScriptEngineException on execution failure
     */
    fun executeScript(sessionId: String, script: String)

    // ── The language seam ─────────────────────────────────────────
    //
    // Two routes reach a Lua engine from `datamodel="ecmascript"`, and they
    // fail differently: the engine's own input adapter rewriting the author's
    // text, and `sce-build`'s frontend having emitted Lua at build time. The
    // members below are what lets the second one exist here at all.
    // `docs/SCE_LUA_TRANSLATION_SEAM.md` carries the argument; C++'s
    // `IScriptEngine` landed the same shape on 2026-08-28.
    //
    // ⚠ A count of them is deliberately not written here. Every entry point
    // that carries the author's text needs an arm, not a chosen few, and the
    // three that landed second — `evaluateCondition`, `assign`,
    // `executeForeach` — were missing for a day while a sentence here said the
    // seam existed. What answers "are they all covered" is a predicate over the
    // engine, not a number in a comment: `ScriptLanguageSeamTest`'s
    // `everyRewriteIsReachedThroughTheSeamBranch`.

    /**
     * The language this engine evaluates natively.
     *
     * The engine-side mirror of the manifest's `script_engine_language`. An
     * ECMAScript engine answers [ScriptLanguage.ECMAScript] and needs nothing
     * else; a Lua engine answers [ScriptLanguage.Lua] and says so, which is
     * what makes "this backend ships an engine that is not ECMAScript" a fact
     * the code states rather than a fact its documentation claims.
     */
    fun nativeLanguage(): ScriptLanguage = ScriptLanguage.ECMAScript

    /**
     * Whether this engine can be handed text in @p language.
     *
     * True for the native language, and for any language the engine owns an
     * ADAPTER for. A Lua engine with an ECMAScript rewriter accepts both; an
     * ECMAScript engine accepts only ECMAScript, which is what makes
     * QuickJS-handed-Lua a refusal rather than a syntax error in someone
     * else's language.
     */
    fun acceptsLanguage(language: ScriptLanguage): Boolean = language == nativeLanguage()

    /**
     * §scxml-5.3: Evaluate an expression that knows what language it is in.
     *
     * ⚠ **Do not override this.** It is the contract, not an engine detail:
     * the refusal below has to happen for every engine, and an engine that
     * implemented this member could forget it. What an engine implements is
     * [doEvaluateExpr]. C++ spells the same rule by making its entry points
     * non-virtual; Kotlin cannot say `final` on an interface member, so the
     * rule is stated here and `theLanguageContractIsNotAnEngineDetail` in
     * `ScriptLanguageSeamTest` is what holds it.
     */
    fun evaluateExpr(sessionId: String, expr: ScriptSource): Any? {
        refuseUnlessAccepted(expr)
        return doEvaluateExpr(sessionId, expr)
    }

    /**
     * §scxml-5.8: Execute a script that knows what language it is in.
     *
     * ⚠ Not for overriding, for the reason [evaluateExpr] gives. Engines
     * implement [doExecuteScript].
     */
    fun executeScript(sessionId: String, script: ScriptSource) {
        refuseUnlessAccepted(script)
        doExecuteScript(sessionId, script)
    }

    /**
     * The engine's own evaluation, reached only for a language it accepts.
     *
     * The default runs the AUTHOR'S text through the `String` entry point,
     * which is exactly what every engine did before this seam existed. That
     * default is only ever reached with [ScriptLanguage.ECMAScript] — an
     * engine that has not overridden this has not overridden
     * [acceptsLanguage] either, so it accepts nothing else — and an engine
     * that wants the lowered arm overrides it.
     */
    fun doEvaluateExpr(sessionId: String, expr: ScriptSource): Any? =
        evaluateExpr(sessionId, expr.source)

    /** The engine's own execution. See [doEvaluateExpr]. */
    fun doExecuteScript(sessionId: String, script: ScriptSource) {
        executeScript(sessionId, script.source)
    }

    /**
     * §scxml-5.9: Evaluate a guard that knows what language it is in.
     *
     * ⚠ Not for overriding, for the reason [evaluateExpr] gives. Engines
     * implement [doEvaluateCondition].
     *
     * A guard is not a smaller expression: this backend's Lua engine hands its
     * rewriter a `Guard` context the general path does not use, so a seam built
     * only on [evaluateExpr] would leave every `cond` in a generated machine on
     * the rewriting route — which is the majority of what a state machine asks
     * an engine.
     */
    fun evaluateCondition(sessionId: String, expr: ScriptSource): Boolean {
        refuseUnlessAccepted(expr)
        return doEvaluateCondition(sessionId, expr)
    }

    /** The engine's own guard evaluation. See [doEvaluateExpr]. */
    fun doEvaluateCondition(sessionId: String, expr: ScriptSource): Boolean =
        evaluateCondition(sessionId, expr.source)

    /**
     * §scxml-5.3: Assign from an expression that knows what language it is in.
     *
     * ⚠ Not for overriding, for the reason [evaluateExpr] gives. Engines
     * implement [doAssign].
     *
     * BOTH halves carry a language, and [location] did not until 2026-08-29.
     * The argument for keeping it a `String` was that §scxml-5.4 spells a
     * location in the datamodel's own terms rather than the expression
     * language's — true of what the AUTHOR writes, and not true of what
     * reaches an engine: [LuaScriptEngine.doAssign] splices the location into
     * `"$location = $expr"` and runs the result as Lua, so `Var1[0]` written
     * in ECMAScript addressed the wrong element of a 1-based table. C++ had
     * already said so — `to_script_source_location` exists because
     * `AssignmentExecutionHelper` glues the location in front of `=` — and one
     * backend disagreeing with the other about which strings are executable is
     * the shape this seam keeps paying for.
     *
     * The shape questions are still asked of [ScriptSource.source]: whether
     * the target is a system variable, and what a diagnostic calls it, are
     * questions about what the author wrote.
     */
    fun assign(sessionId: String, location: ScriptSource, expr: ScriptSource) {
        refuseUnlessAccepted(location)
        refuseUnlessAccepted(expr)
        doAssign(sessionId, location, expr)
    }

    /** The engine's own assignment. See [doEvaluateExpr]. */
    fun doAssign(sessionId: String, location: ScriptSource, expr: ScriptSource) {
        assign(sessionId, location.source, expr.source)
    }

    /**
     * §scxml-4.6: Iterate an array expression that knows what language it is in.
     *
     * ⚠ Not for overriding, for the reason [evaluateExpr] gives. Engines
     * implement [doExecuteForeach].
     *
     * [item] and [index] are datamodel locations, not expressions, so they stay
     * `String` for the reason [assign] gives.
     */
    fun executeForeach(
        sessionId: String,
        array: ScriptSource,
        item: String,
        index: String,
        body: () -> Unit,
    ) {
        refuseUnlessAccepted(array)
        doExecuteForeach(sessionId, array, item, index, body)
    }

    /** The engine's own iteration. See [doEvaluateExpr]. */
    fun doExecuteForeach(
        sessionId: String,
        array: ScriptSource,
        item: String,
        index: String,
        body: () -> Unit,
    ) {
        executeForeach(sessionId, array.source, item, index, body)
    }

    /**
     * The refusal every guarded entry point makes before any engine code runs.
     *
     * A message about the LANGUAGES, not about the text: an engine handed Lua
     * it cannot read would otherwise report a syntax error in a language its
     * author never wrote, which is the diagnostic this whole seam exists to
     * stop producing.
     */
    private fun refuseUnlessAccepted(unit: ScriptSource) {
        if (acceptsLanguage(unit.language)) return
        throw ScriptEngineException(
            "this engine evaluates ${nativeLanguage().wireName} and was handed " +
                "${unit.language.wireName}, which it has no adapter for: ${unit.text}"
        )
    }

    /**
     * §scxml-5.3: Set a variable in the datamodel.
     *
     * @param sessionId Active session
     * @param name Variable name
     * @param value Variable value (null for "undefined")
     */
    fun setVariable(sessionId: String, name: String, value: Any?)

    /**
     * §scxml-5.3: Get a variable from the datamodel.
     *
     * @param sessionId Active session
     * @param name Variable name
     * @return Variable value (null if undefined)
     */
    fun getVariable(sessionId: String, name: String): Any?

    /**
     * §scxml-6.4: Check if a variable is declared in the datamodel.
     *
     * Used where a name must be a location the session can read, as each name
     * of an `<invoke>` or `<send>` `namelist` must. It is not what decides
     * which handed values a child takes: a state's early-bound `<data>` is
     * declared here too, and only the top-level `<data>` the child was
     * generated with take one (`StateMachineEngine.declareHandedValue`).
     * Returns true if the variable property exists in the session scope.
     *
     * @param sessionId Active session
     * @param name Variable name to check
     * @return true if the variable is declared
     */
    fun hasVariable(sessionId: String, name: String): Boolean

    /**
     * §scxml-5.3: Assign a value to a location using an expression.
     *
     * Evaluates [expr] and assigns the result to [location].
     * Validates that location is not a system variable (_event, _sessionid, etc.).
     *
     * @param sessionId Active session
     * @param location Assignment target variable name
     * @param expr ECMAScript expression to evaluate
     * @throws ScriptEngineException on evaluation failure or invalid location
     */
    fun assign(sessionId: String, location: String, expr: String)

    /**
     * §scxml-5.10: Set the _event system variable for the current event.
     *
     * Must be called before processing an event so that guard conditions
     * and actions can access _event.name, _event.data, etc.
     *
     * @param sessionId Active session
     * @param args [SetCurrentEventArgs] bundling event name + 6 metadata fields
     * @return which rung of §scxml-B-2-8-1 the payload got. The implementation
     *   is walking that ladder either way, and the rung is the one fact about
     *   a delivered event that nothing else can recover afterwards — see
     *   [PayloadReading]. An implementation that binds no payload returns
     *   [PayloadReading.Absent]; one that cannot tell the rungs apart must not
     *   guess, because a wrong [PayloadReading.Undecodable] is a host chasing
     *   a payload that arrived intact.
     */
    fun setCurrentEvent(sessionId: String, args: SetCurrentEventArgs): PayloadReading

    /**
     * Clear the _event system variable.
     *
     * Called for eventless (null) transitions where no event is active.
     *
     * @param sessionId Active session
     */
    fun clearCurrentEvent(sessionId: String)

    /**
     * §scxml-5.9.2: Register In() predicate callback.
     *
     * The callback checks whether a state ID is in the active configuration.
     * Used by ECMAScript In() function to query the state machine.
     *
     * @param sessionId Active session
     * @param callback Function that returns true if the state ID is active, or null to unregister
     */
    fun setStateQueryCallback(sessionId: String, callback: ((String) -> Boolean)?)

    /**
     * §scxml-4.6: Execute foreach iteration over an array variable.
     *
     * Iterates over the array, setting item/index variables for each element,
     * and calls [body] for each iteration.
     *
     * @param sessionId Active session
     * @param array ECMAScript expression that evaluates to an array
     * @param item Variable name to bind the current element
     * @param index Variable name to bind the current index (empty string if not used)
     * @param body Callback executed for each iteration
     * @throws ScriptEngineException if array is not iterable or execution fails
     */
    fun executeForeach(
        sessionId: String,
        array: String,
        item: String,
        index: String,
        body: () -> Unit
    )

    /**
     * §scxml-5.3.1: Load external data source content at runtime.
     *
     * C++ DataModelInitHelper::initializeVariableFromSrc pattern.
     * Resolves file:// URIs relative to [basePath] and returns file content.
     *
     * @param src Source URI (e.g., "file:test552.txt")
     * @param basePath Base directory for relative path resolution
     * @return File content as string, or null if resolution fails
     */
    fun loadDataFromSrc(src: String, basePath: String): String? = null

    /**
     * §scxml-B-2: Parse raw data value as XML DOM, JSON, or space-normalized string.
     *
     * C++ parseEventData() pattern. Used for:
     * - Inline <content> in <data> elements (§scxml-5.3.2)
     * - External <data src="..."> file content
     * - Event data in <send>/<content>
     *
     * Detection order:
     * 1. XML (starts with '<') → DOM object with getElementsByTagName()/getAttribute()
     * 2. JSON → parsed JavaScript value
     * 3. Plain text → space-normalized string (collapse whitespace, strip leading/trailing)
     *
     * @param sessionId Active session (needed for creating JS-compatible objects)
     * @param data Raw data string
     * @return Parsed value suitable for the script engine's datamodel
     */
    fun parseDataValue(sessionId: String, data: String): Any? = data
}

/**
 * Parameter object for the §scxml-5.10 [ScxmlScriptEngine.setCurrentEvent] boundary.
 *
 * Bundles the seven `_event.*` metadata fields (name + 6 metadata) that every
 * script engine impl must surface before guard evaluation / action execution.
 * The empty string in [sendId], [origin], [originType] or [invokeId] is a field
 * the processor left blank (§scxml-5.10), which an ECMAScript binding surfaces
 * as undefined and a Lua binding as nil, never as `''`
 * (`tests/ecmascript/event_blank_fields.json`).
 * Cross-language sibling: `SCE::SetCurrentEventArgs` in C++ and
 * `sce_rust_runtime::SetCurrentEventArgs` in Rust.
 */
data class SetCurrentEventArgs(
    val name: String,
    val data: String = "",
    val type: String = "",
    val sendId: String = "",
    val origin: String = "",
    val originType: String = "",
    val invokeId: String = ""
)

/**
 * The system variables an engine binds, which a script cannot change; the
 * clause is the one [ScxmlScriptEngine.setupSystemVariables] and
 * [ScxmlScriptEngine.setCurrentEvent] cite.
 *
 * "The Processor MUST cause any attempt to change the value of a system
 * variable to fail and MUST place the error 'error.execution' on the internal
 * event queue." An engine refuses every write of one of these names, and,
 * for `_event` and `_ioprocessors`, every write into the value the
 * ECMAScript data model gives each, by failing the script that made it; the
 * caller turns that failure into `error.execution`. Which writes are refused
 * is `tests/ecmascript/system_variable_writes.json`, which every engine is
 * held to. The Lua engine names these in the shared `ecma_semantics.lua`
 * instead, where its binding lives.
 */
val SYSTEM_VARIABLE_NAMES: Set<String> = setOf("_event", "_sessionid", "_name", "_ioprocessors")

/**
 * Which reading of §scxml-B-2-8-1 a payload actually got.
 *
 * The clause gives `_event.data` three readings and no fourth: content the
 * processor can interpret as XML becomes a DOM, content it can interpret as a
 * value becomes that value, and "otherwise, the Processor MUST treat the
 * content as a space-normalized string literal". Every engine here walks that
 * ladder, and until now every engine dropped which rung it landed on.
 *
 * Dropping it is what makes a lost payload silent. Measured 2026-08-22 on
 * three independent Lua implementations (mlua, go-lua and Lua 5.4), a host
 * that hands over `{["milestone"]="refined"}` — Lua's own table syntax — gets
 * the third rung, and a document that then reads `_event.data.milestone`
 * assigns nothing. In the worked supervision loop that emptied `start_prompt`
 * as well, so the restarted session was primed with an empty string and the
 * run converged anyway. Nothing failed; the information stopped existing.
 *
 * [Undecodable] is the one a host acts on, and it is not the engine guessing
 * from a leading brace: the script engine reports it because it ATTEMPTED a
 * structured read and that read failed, which is a fact only the ladder holds.
 *
 * Cross-language siblings: `SCE::PayloadReading` (C++),
 * `sce_rust_runtime::PayloadReading`, `sce.PayloadReading` (Go) and
 * `sce_runtime.payload_reading.PayloadReading` (Python).
 */
enum class PayloadReading {
    /** The event carried no payload, so no rung applies. */
    Absent,

    /** Rung one: read as an XML document, bound as a DOM. */
    Dom,

    /** Rung two: read as a value, bound as that value. */
    Structured,

    /**
     * Rung three, and nothing suggested the content was structured. A
     * `<content>` element holding prose lands here, and that is correct —
     * W3C test 562 pins it.
     */
    Text,

    /**
     * Rung three, taken AFTER a structured read was attempted and failed.
     *
     * The payload announced itself as structure and the datamodel could not
     * read it, so `_event.data` holds the raw characters and every
     * `_event.data.<field>` the document reads is empty.
     */
    Undecodable;

    companion object {
        /**
         * Which third-rung reading a payload that fell through to text
         * deserves.
         *
         * The clause treats prose and a malformed object identically — both
         * are "otherwise" — and a host does not. This is the one place that
         * rule is written, so the ladder's implementations mirror a definition
         * instead of each deciding for itself what "looks structured" means.
         *
         * The test is the opening character, and deliberately only `{` and
         * `[`. A number, a bare word or a quoted string is what an author
         * writes in a `<content>` element, and W3C test 562 requires those to
         * arrive as text without complaint; an object or an array is what a
         * host CONSTRUCTS, and nobody constructs one by accident. Widening
         * this to "anything not obviously prose" would report the ladder
         * working as a defect, which is the failure that gets a diagnostic
         * ignored.
         */
        fun ofText(payload: String): PayloadReading {
            val trimmed = payload.trimStart()
            return if (trimmed.startsWith("{") || trimmed.startsWith("[")) Undecodable else Text
        }
    }
}

/**
 * Exception thrown by [ScxmlScriptEngine] on evaluation or execution failure.
 *
 * §scxml-5.9: Callers should catch this and raise error.execution.
 *
 * Open for [ScriptLibraryNotLoadedException], the failure of a session's
 * creation that names the shared library as the step that failed.
 */
open class ScriptEngineException(message: String, cause: Throwable? = null) :
    RuntimeException(message, cause)

/**
 * Why a value was not copied out of the script engine that holds it: it opens a
 * container inside [Json.MAX_DEPTH] others, which one that holds itself does
 * too. The bound is that of a JSON text, which is what a value leaves its engine
 * to become (docs/adr/0246, D2).
 */
const val VALUE_NESTS_TOO_DEEP: String =
    "the value nests deeper than the ${Json.MAX_DEPTH} levels a value leaves its script engine at, or holds itself"

/**
 * Thrown by an executable-content element that has already raised its own
 * error.execution, to end the block it sits in (§scxml-4.9) from inside an
 * [ScxmlScriptEngine.executeForeach] body — a lambda a `return` cannot leave.
 *
 * Distinct from [ScriptEngineException] because the `<foreach>` that catches
 * it must raise nothing more: the error is already on the queue, and a second
 * one would be an event the document never caused.
 */
class ActionBlockAbort : RuntimeException("executable content block ended by an error already raised")
