// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Kotlin Lua — Lua 5.4 implementation of ScxmlScriptEngine
//
// Drop-in replacement for RhinoScriptEngine using Lua 5.4 via JNI.
// ECMAScript expressions are lowered to Lua by sce-build's ECMAScript frontend,
// and what it refuses is refused (W3C SCXML §scxml-5.9.1) rather than guessed at.
// Each session gets an isolated lua_State for full variable isolation.
//
// C++ parity: sce/src/scripting/LuaEngine.cpp

package com.sce.scripting.lua

import com.sce.runtime.IoProcessorDescriptor
import com.sce.runtime.Json
import com.sce.runtime.SceXmlDom
import com.sce.runtime.PayloadReading
import com.sce.runtime.ScriptEngineException
import com.sce.runtime.ScriptLanguage
import com.sce.runtime.ScriptLibraryNotLoadedException
import com.sce.runtime.ScriptSource
import com.sce.runtime.ScxmlScriptEngine
import com.sce.runtime.SetCurrentEventArgs
import com.sce.runtime.VALUE_NESTS_TOO_DEEP
import com.sce.runtime.assignmentOperand
import org.w3c.dom.Node

/**
 * Lua 5.4, running SCXML expressions that `sce-build`'s ECMAScript frontend
 * PARSED and lowered.
 *
 * **What answers ECMAScript here is a parser, not a pass over text.** The
 * author's expression goes to the frontend — the same one every backend's
 * build-time lowering uses, reached at run time through `sce_lua_jni` — and
 * what comes back is Lua the parse produced. That is the whole reason the
 * disagreements this header used to enumerate are gone: `0 && x`, `1 == '1'`,
 * `-7 % 3` and a computed array index were all cases a rewriting pass could
 * not reach, because no pass that replaces text can say where an operand ends.
 *
 * **Which cases it still answers differently** is not written here, because a
 * count in prose is the one thing nothing can re-answer. It is enumerated,
 * clause by clause, in `tests/ecmascript/kotlin_lua_divergences.json`, and
 * `EcmaScriptSemanticsTest.theLuaEngineDivergesExactlyWhereItIsDeclaredTo`
 * holds this engine to that list in BOTH directions: a case that starts
 * disagreeing without being declared is red, and a declared case that has been
 * repaired is red too. The C++ selection has its own list beside it
 * (`lua_engine_divergences.json`) — two measurements of two engines that now
 * share a frontend, neither derivable from the other.
 *
 * That list is what this paragraph used to lack. It carried two counts —
 * "27 of its 58" here and "26 of 58" for C++ — under a sentence claiming the
 * test held them to the measurement. It held neither; it asserted only that
 * the failure set was not empty, which one disagreement satisfies as well as
 * fifty. The shared table had meanwhile grown to 98 cases, so both
 * denominators named a table that no longer existed.
 *
 * ⚠ **There is no second answer left.** An expression the frontend refuses —
 * one naming something the session's [LoweringScope] has not been told about,
 * or text its parser will not read — is REFUSED (§scxml-5.9.1), and the caller
 * raises `error.execution`. It used to be handed to a text rewriter and
 * guessed at instead; an empty divergence list said the frontend answers the
 * shared table and never said anything about that second answer, which is why
 * `kotlin-retire-rewriter` was its own claim with its own witness rather than
 * a corollary of the list emptying. `docs/SCE_LUA_TRANSLATION_SEAM.md` records
 * both halves, now closed on both backends.
 *
 * This header used to read "For AOSP/AAOS production, this replaces Rhino
 * with a faster native engine". It is faster, and while a rewriting pass was
 * the only answer that sentence sent a reader building an AAOS product to an
 * engine that answered their guards wrong. Rhino and QuickJS remain the
 * engines that answer ECMA-262 by BEING ECMAScript implementations; this one
 * answers it by lowering, and what it can lower is decided by the scope.
 *
 * Each session gets its own lua_State (variable isolation) and its own
 * [LoweringScope] — the names the frontend may resolve, fed by `<data id>`,
 * by `<assign>`, by `<foreach>` and by what a `<script>` chunk's top level
 * introduces.
 */
class LuaScriptEngine : ScxmlScriptEngine {

    /**
     * Opaque handle for Lua values (functions, metatabled tables) that cannot survive
     * Kotlin round-trip. Stored in Lua registry via luaL_ref, retrieved via lua_rawgeti.
     * Must be consumed via [setVariable] or explicitly released via [unrefIfNeeded].
     *
     * `originHandle` records the lua_State the ref was created in so that
     * cross-session reuse can be rejected; the registry is per-state, so reading
     * `rawgeti(otherState, registryIndex, key)` would silently return whatever
     * happens to live at that key in the other state (or nil).
     */
    private data class LuaRef(val registryKey: Int, val originHandle: Long)

    private data class Session(
        val handle: Long,  // lua_State pointer
        /** The id the session was created under ([createSession]). */
        val id: String,
        /**
         * The `_name` the session was bound with ([setupSystemVariables]),
         * which for a generated machine is its document's name (§scxml-5.10).
         * Null until the system variables are bound, and for a session a
         * caller made without binding them.
         */
        var name: String? = null,
        var stateQueryCallback: ((String) -> Boolean)? = null,
        val declaredVars: MutableSet<String> = mutableSetOf(),
        val activeRefs: MutableSet<Int> = mutableSetOf(),
        /**
         * The names this session holds, as `sce-build`'s ECMAScript frontend
         * sees them (W3C SCXML §scxml-5.3, §scxml-5.8).
         *
         * Per session rather than per engine, because it is the set of names
         * one session's datamodel holds: two sessions of the same document may
         * legitimately differ, and one session's names must never answer for
         * another's.
         */
        val loweringScope: LoweringScope = LoweringScope(),
        /**
         * The names already offered to [loweringScope].
         *
         * The frontend accepts a re-declaration, so this is not for
         * correctness; it keeps a `<data id>` that is assigned on every
         * macrostep from crossing the JNI boundary once per assignment.
         */
        val offeredToScope: MutableSet<String> = mutableSetOf(),
        /**
         * The global names the RUNTIME installed, taken before the document
         * ran anything.
         *
         * Every later reading of Lua's global table is read against this, so
         * that [offerDocumentGlobalsToScope] offers the datamodel's names and
         * not the interpreter's own furniture.
         */
        val runtimeGlobals: MutableSet<String> = mutableSetOf()
    )

    private val sessions = mutableMapOf<String, Session>()

    /**
     * Record which half answered one lowering: the frontend, or a refusal.
     *
     * ⚠ THIS IS THE COUNTER `kotlin-retire-rewriter` NEEDED, and it did not
     * exist before 2026-08-30. The seam document said "empty is not retired"
     * and named the fallback as the remaining claim, but nothing counted the
     * fallback, so "how far is this backend from retirement" had no answer a
     * reader could re-derive — only prose saying some expressions still reach
     * it. It counted `rewriter` while the rewriter stood; the rewriter is
     * retired, so the second half is now `refused`, which is the event that
     * replaced it at exactly those call sites.
     *
     * ⚠⚠ THE SILENT PATH IS DELIBERATE. With no property set this is one
     * `getProperty` and a return, so a production run pays nothing and no file
     * is created. What it must NOT do is be silently absent when the property
     * IS set — measured 2026-08-30, the first two attempts at this counter
     * wrote to `System.err`, Gradle swallowed the test JVM's stderr, and the
     * probe reported `0` twice over a run that in fact took the fallback 100
     * times. A zero that a swallowed stream and an untaken branch produce
     * identically is not a measurement, which is why the census records the
     * frontend's SUCCESSES too: the ceiling is meaningless without a positive
     * control saying the path ran at all.
     *
     * ⚠⚠ Each line names the SESSION that asked, between the kind and the
     * text: `outcome`, `kind`, the session's `_name` (its id when it was
     * never bound one), then the text. A text alone said that some case
     * reached it and never which, so a declared refusal that went missing
     * from one run could not tell a case that stopped asking from a case
     * whose scope already held the name. The gate prints a missing entry's
     * lines by session for that reason.
     */
    private fun recordLowering(outcome: String, kind: String, session: Session, text: String) {
        val path = System.getProperty(LOWERING_CENSUS_PROPERTY) ?: return
        val producer = (session.name ?: session.id).replace('\t', ' ').replace('\n', ' ')
        synchronized(LuaScriptEngine::class.java) {
            java.io.File(path).appendText("$outcome\t$kind\t$producer\t$text\n")
        }
    }

    override fun createSession(sessionId: String) {
        val handle = LuaNative.newState()
        if (handle == 0L) throw ScriptEngineException("Failed to create Lua state")
        val session = Session(handle = handle, id = sessionId)
        sessions[sessionId] = session
        // A creation that fails keeps no session (docs/adr/0096): a library
        // chunk that does not load is a [ScriptLibraryNotLoadedException], and
        // whatever else the setup throws is the creation's own failure; either
        // way the state is closed and the session is not filed.
        try {
            registerBuiltins(handle)
        } catch (failure: Exception) {
            destroySession(sessionId)
            throw failure
        }
        // Taken here and nowhere else: after the runtime has installed
        // everything it installs and before the document has run anything.
        session.runtimeGlobals.addAll(LuaNative.globalNames(handle))
    }

    override fun destroySession(sessionId: String) {
        val session = sessions.remove(sessionId) ?: return
        val regIdx = LuaNative.registryIndex()
        for (ref in session.activeRefs) {
            LuaNative.unref(session.handle, regIdx, ref)
        }
        LuaNative.closeState(session.handle)
        // The scope is native memory with the session's lifetime, like the Lua
        // state beside it. `close()` is idempotent, so a teardown that runs
        // twice is a second no-op rather than a double free.
        session.loweringScope.close()
    }

    override fun setupSystemVariables(
        sessionId: String,
        machineName: String,
        ioProcessors: List<IoProcessorDescriptor>,
    ) {
        // A bind on a session this engine does not hold binds nothing, and a
        // machine started over it would have no system variables, so it is a
        // failure the start is refused for (docs/adr/0096).
        val session = sessions[sessionId]
            ?: throw ScriptEngineException("Session not found: $sessionId")
        val L = session.handle
        session.name = machineName

        // §scxml-5.10: each bound read-only, through [bindSystemVariable].
        LuaNative.pushString(L, sessionId)
        bindSystemVariable(L, "_sessionid")

        LuaNative.pushString(L, machineName)
        bindSystemVariable(L, "_name")

        // §scxml-C-1-1 / §scxml-C-2-3: one entry per processor the deployment
        // supports, each with a 'location' field holding the address that
        // reaches this session through it. Names and locations are decided by
        // IoProcessors.build, so this engine's view of `_ioprocessors` matches
        // every other backend's. The tables are fresh and have no metatable,
        // so the `setField`s below cannot meet a refusal; the binding makes
        // each entry read-only.
        LuaNative.createTable(L, 0, ioProcessors.size)
        for (processor in ioProcessors) {
            LuaNative.createTable(L, 0, 1)
            LuaNative.pushString(L, processor.location)
            LuaNative.setField(L, -2, "location")
            LuaNative.setField(L, -2, processor.name)
        }
        bindSystemVariable(L, "_ioprocessors")

        session.declaredVars.addAll(listOf("_sessionid", "_name", "_ioprocessors", "_event"))
        // §scxml-5.10: the system variables are part of the datamodel a guard
        // may name, so the frontend has to be able to resolve them too. Without
        // this every `cond="_event.data.x"` in the corpus would be refused and
        // fall back to the rewriter, which is most of what a W3C document asks.
        for (name in session.declaredVars) {
            offerToScope(session, name)
        }
    }

    override fun evaluateCondition(sessionId: String, expr: String): Boolean =
        doEvaluateCondition(sessionId, ScriptSource.ecmascript(expr))

    override fun doEvaluateCondition(sessionId: String, expr: ScriptSource): Boolean {
        val session = sessions[sessionId]
            ?: throw ScriptEngineException("Session not found: $sessionId")

        val luaExpr = loweredConditionOf(expr, session)
        return evaluateLuaBoolean(session, luaExpr, expr.source)
    }

    /**
     * This engine's own language, stated rather than documented.
     *
     * Lua is what it evaluates. What lets it accept the author's ECMAScript as
     * well is `sce-build`'s frontend, linked beside `lua54` and reached through
     * [LoweringScope] — which is why [acceptsLanguage] is true for both, and
     * why a case this engine answers differently from ECMA-262 is a fact about
     * that pair, enumerated in `tests/ecmascript/kotlin_lua_divergences.json`,
     * not a fact about Lua.
     */
    override fun nativeLanguage(): ScriptLanguage = ScriptLanguage.Lua

    /**
     * Both languages, unconditionally — and the retirement did NOT change this.
     *
     * `docs/SCE_LUA_TRANSLATION_SEAM.md` predicted that deleting the fallback
     * would turn this into "a claim about the frontend being linked rather than
     * an unconditional `true`". Measured when the fallback went: there is no
     * build of this backend without the frontend.
     * `backends/kotlin/lua/src/main/cpp/CMakeLists.txt` links `SCE::Lowering`
     * into `sce_lua_jni` with no option guarding it and says why ("Not
     * optional, and that is the substance rather than caution"). The C++
     * sibling is conditional because `SCE_HAS_LOWERING_FFI` is a real
     * configure-time choice there; making this one conditional would be a
     * predicate whose false arm nothing can reach.
     *
     * ⚠ That CMake comment promised a check called `theFrontendIsLinked` and
     * nothing carried the name for four rounds — a sentence nobody could
     * fault. It exists now (`ScriptLanguageSeamTest`), and this retirement is
     * what makes it exact: with no rewriter behind the frontend, an answer to
     * a closed ECMAScript expression can only have come from the frontend.
     */
    override fun acceptsLanguage(language: ScriptLanguage): Boolean = true

    /**
     * The seam, and it is ONE BRANCH — everything after it is the tail both
     * routes run.
     *
     * Lua the frontend already emitted passes through untouched. The author's
     * ECMAScript is offered to `sce-build`'s ECMAScript frontend, which PARSES
     * it, and what the frontend refuses is REFUSED — there is no second
     * translator behind this any more.
     *
     * What the frontend can answer is decided by the SESSION'S SCOPE: it
     * refuses any expression naming something the scope has not been told
     * about, so an empty scope admits exactly the CLOSED expressions and a
     * session that has declared its `<data id>`s admits the ones that name
     * them. `LoweringScope` carries why.
     *
     * Refusal is a normal answer and it is now the LAST one, which is what
     * §scxml-5.9.1 asks for: an expression the datamodel cannot evaluate
     * places `error.execution` on the internal queue. While
     * `EcmaScriptToLuaTransformer` stood behind this, text the parser could
     * not read was answered WRONGLY rather than refused — `-7 % 3` as 2,
     * `5 ^ 3` as 125 — with no diagnostic anywhere. The C++ engine passed
     * through the same two states and closed its `retire-rewriter` row the
     * same way.
     *
     * The `ReferenceError` below is built from [ScriptSource.source] while the
     * check runs on the lowered text, which is the two-string requirement
     * `ScriptSource` exists for: a document that wrote `nosuchvar[0]` must not
     * be told about `nosuchvar[1]`.
     */
    private fun loweredTextOf(expr: ScriptSource, session: Session): String =
        if (expr.language == ScriptLanguage.Lua) {
            expr.text
        } else {
            session.loweringScope.lowerValue(expr.text)
                ?.also { recordLowering("frontend", "value", session, expr.text) }
                ?: refusedToLower(expr, "value", "expression", session)
        }

    /**
     * As [loweredTextOf], for a `cond` rather than a value.
     *
     * A separate frontend entry point rather than [loweredTextOf] with a flag:
     * §scxml-5.9 truthiness is not Lua's — `0`, `''` and `NaN` are false in
     * ECMAScript and true in Lua — so a guard has to arrive already wrapped in
     * the shared truthiness helper, which is what `to_lua_guard` does and
     * `to_lua_expr` does not.
     */
    private fun loweredConditionOf(expr: ScriptSource, session: Session): String =
        if (expr.language == ScriptLanguage.Lua) {
            expr.text
        } else {
            session.loweringScope.lowerCondition(expr.text)
                ?.also { recordLowering("frontend", "cond", session, expr.text) }
                ?: refusedToLower(expr, "cond", "condition", session)
        }

    /**
     * As [loweredTextOf], for an assignment TARGET rather than a value.
     *
     * A location is not a smaller expression: `sce-build` lowers one with
     * `to_lua_location` rather than `to_lua_expr`, because a write is how this
     * datamodel's globals come into existence and the target is therefore not
     * resolved against what the document declares — which is why the frontend
     * entry point for it takes no scope.
     */
    private fun loweredLocationOf(location: ScriptSource, session: Session): String =
        if (location.language == ScriptLanguage.Lua) {
            location.text
        } else {
            session.loweringScope.lowerLocation(location.text)
                ?.also { recordLowering("frontend", "location", session, location.text) }
                ?: refusedToLower(location, "location", "assignment target", session)
        }

    /**
     * As [loweredTextOf], for a whole script rather than one expression.
     *
     * A chunk asks LESS of the scope than an expression does — `var` bindings
     * are hoisted into the chunk's own frame before anything resolves — so a
     * self-contained body is answered even by an empty scope. What it still
     * asks the scope for is the names it only READS: a `<data id>` the document
     * declared, or a variable an earlier `<script>` introduced.
     */
    private fun loweredScriptOf(script: ScriptSource, session: Session): String =
        if (script.language == ScriptLanguage.Lua) {
            script.text
        } else {
            session.loweringScope.lowerScript(script.text)
                ?.also { recordLowering("frontend", "script", session, script.text) }
                ?: refusedToLower(script, "script", "script", session)
        }

    /**
     * W3C SCXML §scxml-5.9.1: an expression the datamodel cannot evaluate
     * places `error.execution` on the internal queue. That is the
     * specification's whole answer, and it is the one this engine now gives —
     * the refusal is reported, not repaired.
     *
     * The author's own text, never the lowering: this message travels out on
     * `_event.data`, and a refusal has no lowering to name anyway.
     *
     * ⚠ It is recorded in the census as well as thrown. A refusal is a REAL
     * event with a text behind it, so the count of them is what replaced the
     * rewriter's count as this backend's distance measure — and unlike a
     * rewrite, some refusals are the specification working as designed. Which
     * ones is `tests/ecmascript/kotlin_frontend_refusals.json`, held in both
     * directions by `scripts/gates/w3c-kotlin.sh`: an undeclared refusal is
     * red, and so is a declared one nothing produces.
     */
    private fun refusedToLower(source: ScriptSource, kind: String, role: String, session: Session): Nothing {
        recordLowering("refused", kind, session, source.source)
        throw ScriptEngineException(
            "SCE's ECMAScript frontend does not accept this $role: ${source.source}",
        )
    }

    override fun evaluateExpr(sessionId: String, expr: String): Any? =
        doEvaluateExpr(sessionId, ScriptSource.ecmascript(expr))

    override fun doEvaluateExpr(sessionId: String, expr: ScriptSource): Any? {
        val session = sessions[sessionId]
            ?: throw ScriptEngineException("Session not found: $sessionId")

        val luaExpr = loweredTextOf(expr, session)

        // Check undeclared simple variable (W3C SCXML compliance: JS throws ReferenceError)
        if (isUndeclaredSimpleVariable(luaExpr, session)) {
            throw ScriptEngineException("ReferenceError: ${expr.source} is not defined")
        }

        val L = session.handle

        // Try "return expr" first (to get value)
        val wrapped = "return $luaExpr"
        val status = LuaNative.loadAndCall(L, wrapped, 1)
        if (status == 0) {
            return wrapLuaResult(L, session)
        }
        LuaNative.pop(L, 1)  // pop error

        // Fallback: try as assignment statement
        if ('=' in luaExpr && "==" !in luaExpr && "~=" !in luaExpr &&
            "<=" !in luaExpr && ">=" !in luaExpr) {
            val assignStatus = LuaNative.loadAndCall(L, luaExpr, 0)
            if (assignStatus == 0) return null
            val err = LuaNative.getError(L)
            LuaNative.pop(L, 1)
            throw ScriptEngineException("Expression evaluation failed: '${expr.source}' (Lua: $err)")
        }

        throw ScriptEngineException("Expression evaluation failed: '${expr.source}'")
    }

    override fun executeScript(sessionId: String, script: String) =
        doExecuteScript(sessionId, ScriptSource.ecmascript(script))

    override fun doExecuteScript(sessionId: String, script: ScriptSource) {
        val session = sessions[sessionId]
            ?: throw ScriptEngineException("Session not found: $sessionId")

        val luaScript = loweredScriptOf(script, session)
        val err = LuaNative.doString(session.handle, luaScript)
        if (err != null) {
            throw ScriptEngineException("Script execution failed: $err")
        }

        // W3C SCXML §scxml-5.8: a `<script>` that ran has introduced its
        // top-level declarations into the datamodel, so the frontend is told
        // about them — the `declare_chunk` half of the scope, and the half that
        // reaches the variables no `<data id>` names.
        //
        // Only after a successful run: a chunk that raised declared whatever it
        // reached and this cannot say where it stopped.
        //
        // Lua text has no ECMAScript parse to ask, and it used to be skipped
        // entirely on the reasoning that a generated artifact lowers at build
        // time and never asks this engine for a lowering. That reasoning is
        // about a DOCUMENT, and the engine's contract is about a SESSION: it
        // accepts both languages into one global namespace, so a name the Lua
        // door introduced is a name the ECMAScript door must resolve. Lua's own
        // global table is what can say which names those are.
        //
        // ⚠ The two are NOT one call with a different argument, and neither
        // subsumes the other. `var x;` binds a name to undefined — the parser
        // reports it and Lua's global table does not, because assigning nil is
        // how Lua REMOVES a global. A chunk the frontend's parser refuses
        // declares nothing through `declareChunk` and its globals are still in
        // the table. Collapsing this into one reader would silently drop one of
        // those.
        if (script.language == ScriptLanguage.ECMAScript) {
            session.loweringScope.declareChunk(script.text)
        } else {
            offerDocumentGlobalsToScope(session)
        }
    }

    override fun setVariable(sessionId: String, name: String, value: Any?) {
        val session = sessions[sessionId] ?: return
        val L = session.handle
        val below = LuaNative.getTop(L)
        // The name is the document's (`<data id>`), so it may be a system
        // variable's, which the global table refuses (§scxml-5.10). The value
        // has left the stack either way, a value half built included, so the
        // reference it came from is released either way.
        try {
            pushKotlinValue(L, value)
            setGlobal(L, name)
        } finally {
            LuaNative.setTop(L, below)
            unrefIfNeeded(session, value)
        }
        session.declaredVars.add(name)
        offerToScope(session, name)
    }

    /**
     * Tell the frontend about one name this session now holds.
     *
     * Every door that puts a name in a session's namespace comes through here,
     * because the frontend refuses an expression naming anything it has not
     * been told about: a name that reaches the datamodel without reaching the
     * scope is an expression that silently keeps the rewriter's answer.
     */
    private fun offerToScope(session: Session, name: String) {
        if (name.isEmpty() || !session.offeredToScope.add(name)) {
            return
        }
        session.loweringScope.declare(name)
    }

    /**
     * Tell the frontend about the names a Lua chunk left in the global table.
     *
     * The other half of [offerToScope]'s job, for the door the ECMAScript
     * parser cannot see through. Read against the snapshot taken when the
     * session was made, so the interpreter's own furniture — `string`, `math`,
     * the builtins this engine registers — is not offered as if the document
     * had declared it.
     */
    private fun offerDocumentGlobalsToScope(session: Session) {
        for (name in LuaNative.globalNames(session.handle)) {
            if (name !in session.runtimeGlobals) {
                offerToScope(session, name)
            }
        }
    }

    override fun getVariable(sessionId: String, name: String): Any? {
        val session = sessions[sessionId] ?: return null
        val L = session.handle
        LuaNative.getGlobal(L, name)
        return popAsKotlin(L)
    }

    override fun hasVariable(sessionId: String, name: String): Boolean {
        val session = sessions[sessionId] ?: return false
        return name in session.declaredVars
    }

    override fun assign(sessionId: String, location: String, expr: String) =
        doAssign(sessionId, ScriptSource.ecmascript(location), ScriptSource.ecmascript(expr))

    override fun doAssign(sessionId: String, location: ScriptSource, expr: ScriptSource) {
        val session = sessions[sessionId]
            ?: throw ScriptEngineException("Session not found: $sessionId")

        // W3C SCXML B.2: System variables are read-only — asked of the
        // author's spelling, because §scxml-5.10 names `_event` and the rest
        // in the document's language and not in this engine's.
        if (location.source.startsWith("_")) {
            throw ScriptEngineException("Cannot assign to system variable: ${location.source}")
        }

        val luaExpr = loweredTextOf(expr, session)
        // The WRITE TARGET, in this engine's language: it is spliced in front
        // of `=` below and run, so `Var1[0]` has to have become `Var1[1]`
        // before it gets here.
        val luaLocation = loweredLocationOf(location, session)
        val L = session.handle

        // §scxml-5.4: one statement the engine runs itself, for every
        // location, as C++'s `IScriptEngine::assign` runs it. The value never
        // leaves the Lua state, so `_event` (test 329), a DOM userdata held in
        // `_event.data` or a function is the same value at the location
        // afterwards, with no list of spellings to route around a loss.
        val err = LuaNative.doString(L, "$luaLocation = (${assignmentOperand(luaExpr)})")
        if (err != null) {
            throw ScriptEngineException("Assignment failed: ${location.source} = ${expr.source} ($err)")
        }
        session.declaredVars.add(luaLocation.split('.')[0].substringBefore('['))
        // §scxml-5.4: an assignment is how this datamodel's globals come into
        // existence, so the target's root name is one the frontend must be able
        // to resolve afterwards. Taken from the AUTHOR'S spelling rather than
        // from `luaLocation`, for the reason the system-variable check above
        // states: a name is a name in the document's language.
        offerToScope(session, location.source.split('.')[0].substringBefore('['))
    }

    override fun setCurrentEvent(sessionId: String, args: SetCurrentEventArgs): PayloadReading {
        val session = sessions[sessionId] ?: return PayloadReading.Absent
        var reading = PayloadReading.Absent
        val L = session.handle

        LuaNative.createTable(L, 0, 8)
        pushField(L, "name", args.name)
        pushField(L, "type", args.type.ifEmpty { "external" })
        // §scxml-5.10.1 leaves these four blank for some events, and the
        // engine interface carries blank as the empty string; §scxml-B-2-8
        // makes blank ECMAScript undefined, which this engine holds as nil,
        // so `''` is never bound.
        pushBlankableField(L, "sendid", args.sendId)
        pushBlankableField(L, "origin", args.origin)
        pushBlankableField(L, "origintype", args.originType)
        pushBlankableField(L, "invokeid", args.invokeId)

        if (args.data.isNotEmpty()) {
            // Every rung of the ladder leaves a value on the stack, so the
            // reading is what it answers with rather than whether it managed
            // to push one — the `false` this used to return could only mean
            // "nothing pushed", which no rung produces.
            reading = parseDataValueInternal(L, args.data)
            LuaNative.setField(L, -2, "data")
        } else {
            LuaNative.pushNil(L)
            LuaNative.setField(L, -2, "data")
        }

        // §scxml-5.10: the table is complete before it is bound, because the
        // binding is read-only and nothing is written into `_event` after it.
        bindSystemVariable(L, "_event")
        return reading
    }

    override fun clearCurrentEvent(sessionId: String) {
        val session = sessions[sessionId] ?: return
        LuaNative.pushNil(session.handle)
        bindSystemVariable(session.handle, "_event")
    }

    override fun setStateQueryCallback(sessionId: String, callback: ((String) -> Boolean)?) {
        sessions[sessionId]?.stateQueryCallback = callback
    }

    override fun executeForeach(
        sessionId: String, array: String, item: String,
        index: String, body: () -> Unit
    ) = doExecuteForeach(sessionId, ScriptSource.ecmascript(array), item, index, body)

    override fun doExecuteForeach(
        sessionId: String, array: ScriptSource, item: String,
        index: String, body: () -> Unit
    ) {
        val session = sessions[sessionId]
            ?: throw ScriptEngineException("Session not found: $sessionId")

        if (!isLegalVariableName(item))
            throw ScriptEngineException("Illegal foreach item variable name: '$item'")
        if (index.isNotEmpty() && !isLegalVariableName(index))
            throw ScriptEngineException("Illegal foreach index variable name: '$index'")

        val L = session.handle
        val luaArray = loweredTextOf(array, session)

        // Evaluate array expression
        val status = LuaNative.loadAndCall(L, "return $luaArray", 1)
        if (status != 0) {
            val err = LuaNative.getError(L)
            LuaNative.pop(L, 1)
            throw ScriptEngineException("Foreach array evaluation failed: ${array.source} ($err)")
        }

        if (!LuaNative.isTable(L, -1)) {
            LuaNative.pop(L, 1)
            throw ScriptEngineException("Foreach expression is not an array: ${array.source}")
        }

        // W3C SCXML 4.6: foreach auto-declares item/index variables
        session.declaredVars.add(item)
        if (index.isNotEmpty()) session.declaredVars.add(index)
        // The same declaration, told to the frontend: the body's expressions
        // name `item` and `index`, and one the scope has not been told about is
        // refused.
        offerToScope(session, item)
        if (index.isNotEmpty()) offerToScope(session, index)

        // A body element that fails ends the loop by throwing (W3C SCXML 4.9),
        // so the array table is popped however the loop is left; a skipped pop
        // would leave it under every later value on this session's stack.
        try {
            val length = LuaNative.rawLen(L, -1)
            for (i in 1..length) {
                // Set item variable, to the element itself: it never leaves the
                // Lua state, so one of any depth is an item (docs/adr/0246, D2)
                // and an object is the object the array holds. Both names are
                // the document's, so a system variable's is refused here
                // (§scxml-5.10) and ends the loop as the <foreach>'s own error.
                LuaNative.rawGetI(L, -1, i)
                setGlobal(L, item)

                // Set index variable (0-based for ECMAScript compatibility)
                if (index.isNotEmpty()) {
                    LuaNative.pushInteger(L, i - 1)
                    setGlobal(L, index)
                }

                body()
            }
        } finally {
            LuaNative.pop(L, 1)  // pop array table
        }
    }

    override fun loadDataFromSrc(src: String, basePath: String): String? {
        val filename = if (src.startsWith("file:")) src.substring(5) else src
        val file = java.io.File(basePath, filename)
        return try {
            file.readText(Charsets.UTF_8).trim()
        } catch (_: Exception) {
            null
        }
    }

    override fun parseDataValue(sessionId: String, data: String): Any? {
        val session = sessions[sessionId] ?: return data
        val L = session.handle
        // Every rung of §scxml-B-2-8-1 pushes a value — the third one pushes
        // the space-normalized string — so the branch that used to return the
        // raw `data` when nothing was pushed was unreachable. What the helper
        // reports now is WHICH rung, which is the fact `setCurrentEvent` needs
        // and this caller does not: a `<data>` element's value is whatever the
        // ladder made of it either way.
        parseDataValueInternal(L, data)
        return wrapLuaResult(L, session)
    }

    // === Private Helpers ===

    /**
     * Convert Lua stack top to Kotlin, using LuaRef only for values
     * that cannot survive the round-trip (functions, metatabled tables).
     * Plain tables are converted to Kotlin List/Map directly.
     */
    private fun wrapLuaResult(L: Long, session: Session): Any? {
        if (LuaNative.isFunction(L, -1)) {
            val ref = LuaNative.ref(L, LuaNative.registryIndex())
            session.activeRefs.add(ref)
            return LuaRef(ref, session.handle)
        }
        if (LuaNative.isTable(L, -1) && LuaNative.getMetatable(L, -1)) {
            // Sentinel tables (_NULL, _UNDEFINED) have metatables but are safe to convert,
            // and so are the read-only views `_event` and `_ioprocessors` are bound as:
            // their own table is empty too, and [luaToKotlin] reads them through `pairs`.
            val isSentinel = LuaNative.rawLen(L, -1) == 0L && !hasNonMetaKeys(L, -1)
            if (!isSentinel) {
                // DOM object or similar — preserve via registry
                val ref = LuaNative.ref(L, LuaNative.registryIndex())
                session.activeRefs.add(ref)
                return LuaRef(ref, session.handle)
            }
        }
        return popAsKotlin(L)
    }

    /**
     * The value at the top of the stack as a Kotlin one, popped whatever comes
     * of the reading: a refusal inside a nested value leaves the containers it
     * stood in on the stack, and they go with it.
     */
    private fun popAsKotlin(L: Long): Any? {
        val below = LuaNative.getTop(L) - 1
        try {
            return luaToKotlin(L, -1, standsIn = 0)
        } finally {
            LuaNative.setTop(L, below)
        }
    }

    /**
     * Room on the Lua stack for one more container of a value that crosses,
     * asked for before the container is opened, in either direction. Without it
     * a value nested past what Lua keeps for a native caller is written past the
     * stack's end.
     */
    private fun roomForAContainer(L: Long) {
        if (!LuaNative.checkStack(L, CONTAINER_SLOTS)) {
            throw ScriptEngineException("a value nests past the Lua stack")
        }
    }

    /** Check if table at index has any non-metatable keys (i.e., has actual data). */
    private fun hasNonMetaKeys(L: Long, index: Int): Boolean {
        LuaNative.pushNil(L)
        val tableIndex = if (index < 0) index - 1 else index
        val hasKey = LuaNative.next(L, tableIndex) != 0
        if (hasKey) LuaNative.pop(L, 2) // pop key+value
        return hasKey
    }

    /** Release a consumed LuaRef from the registry and session tracking. */
    private fun unrefIfNeeded(session: Session, value: Any?) {
        if (value is LuaRef) {
            if (value.originHandle != session.handle) {
                throw ScriptEngineException(
                    "Cross-session LuaRef rejected: registryKey=${value.registryKey} " +
                        "origin=0x${value.originHandle.toString(16)} " +
                        "target=0x${session.handle.toString(16)}")
            }
            session.activeRefs.remove(value.registryKey)
            LuaNative.unref(session.handle, LuaNative.registryIndex(), value.registryKey)
        }
    }

    /**
     * Load the shared library into the new state [L]: every chunk below is part
     * of it, and one that does not load fails the creation as the `library`
     * step ([loadLibraryChunk]) rather than leaving a session that answers part
     * of the language (docs/adr/0096).
     */
    private fun registerBuiltins(L: Long) {
        // Sandbox — remove dangerous libraries before any user code runs
        loadLibraryChunk(L, "the sandbox") {
            """
            os = nil
            io = nil
            loadfile = nil
            dofile = nil
            require = nil
            """.trimIndent()
        }

        // Null/undefined sentinels — C++ parity: lightuserdata with tags
        // Using tables with unique metatables as sentinels, checked by rawequal
        loadLibraryChunk(L, "the null and undefined sentinels") {
            """
            _NULL = setmetatable({}, {__tostring = function() return "null" end})
            _UNDEFINED = setmetatable({}, {__tostring = function() return "undefined" end})
            """.trimIndent()
        }

        // `_scxml_truthy`, `_typeof`, `_isArray`, `_indexOf`, `_concat`,
        // `parseInt` and `parseFloat` were written out here too, one of six
        // implementations of one meaning. They come from
        // `loadEcmaSemantics()` below now — the shared file every backend
        // loads — because the six drifted: measured 2026-08-16 against
        // `tests/ecmascript/ecma262_semantics.json`, this copy's `_indexOf`
        // ignored its `from` argument and refused a non-string needle, and
        // its `parseInt` answered 0 where the clause says NaN.

        // String metatable __add for + operator coercion. `tostring` is read
        // where ecma_semantics.lua, loaded below, holds it: a document's
        // variable may be named `tostring`.
        loadLibraryChunk(L, "the string concatenation metatable") {
            """
            local mt = getmetatable("")
            if mt then
                mt.__add = function(a, b)
                    return _sce_engine.tostring(a) .. _sce_engine.tostring(b)
                end
            end
            """.trimIndent()
        }

        // debug.setmetatable for non-object property access — C++ parity
        // Allows (1).bar and true.foo to return nil instead of erroring
        loadLibraryChunk(L, "the property access of non-objects") {
            """
            debug.setmetatable(0, {__index = function() return nil end})
            debug.setmetatable(true, {__index = function() return nil end})
            """.trimIndent()
        }

        // In() predicate — delegates to Kotlin callback via global lookup
        // Since JNI callbacks are expensive, we store a lookup table that Kotlin updates
        LuaNative.createTable(L, 0, 0)
        setGlobal(L, "__sce_active_states")
        loadLibraryChunk(L, "the In() predicate") {
            """
            function In(stateId)
                return __sce_active_states[stateId] == true
            end
            """.trimIndent()
        }

        // W3C SCXML B.2: the ECMAScript operators Lua does not share — `+`,
        // `==` and the bitwise family. Single Source of Truth at
        // sce/include/scripting/ecma_semantics.lua; the code sce-build emits
        // calls these by name on every backend.
        //
        // §scxml-5.10: the same file defines `_scxml_bind_system`, the one way
        // a system variable is bound, and makes the global table refuse a
        // write of one. A session it did not load into cannot bind its system
        // variables read-only, so a failed load fails the session here rather
        // than at its first binding.
        loadLibraryChunk(L, "ECMAScript semantics") { loadEcmaSemantics() }

        // W3C SCXML B.2: JSON.stringify / JSON.parse (Single Source of Truth)
        // Shared with C++ LuaEngine (CMake header) and Rust sce-rust-lua (include_str!)
        // via sce/include/scripting/json_builtins.lua — see ARCHITECTURE.md.
        // Its result used to be discarded, so a JSON library that did not load
        // left a session whose `JSON.stringify` was absent.
        loadLibraryChunk(L, "JSON builtins") { loadJsonBuiltins() }

        // `Object.keys` comes from `loadEcmaSemantics()` above with the rest
        // of the engine vocabulary. Defining it HERE also put it after that
        // load, so this copy is what a document reached — which is the shape
        // that lets a per-engine copy outlive the shared definition silently.

        // W3C DOM: Register metatable once at session init, not per-element
        loadLibraryChunk(L, "the DOM read surface") { DOM_METATABLE_SETUP }
    }

    /**
     * Run the library chunk [chunk] names in the state [L], or throw
     * [ScriptLibraryNotLoadedException] naming it as [library]: when the chunk
     * cannot be read (a resource the build did not copy), and when it does not
     * run. The answer of `doString` is never dropped here, since a chunk that
     * did not load leaves the session without part of the language and nothing
     * would say so until a document met the gap.
     */
    private fun loadLibraryChunk(L: Long, library: String, chunk: () -> String) {
        val text = try {
            chunk()
        } catch (failure: IllegalStateException) {
            throw ScriptLibraryNotLoadedException(library, failure.message ?: "the chunk could not be read", failure)
        }
        LuaNative.doString(L, text)?.let { err ->
            throw ScriptLibraryNotLoadedException(library, err)
        }
    }

    /**
     * Update the In() predicate state table for a session.
     * Called by StateMachineEngine before processing events.
     */
    fun updateActiveStates(sessionId: String, activeStateIds: Set<String>) {
        val session = sessions[sessionId] ?: return
        val L = session.handle

        LuaNative.createTable(L, 0, activeStateIds.size)
        for (stateId in activeStateIds) {
            LuaNative.pushBoolean(L, true)
            LuaNative.setField(L, -2, stateId)
        }
        setGlobal(L, "__sce_active_states")
    }

    private fun evaluateLuaBoolean(session: Session, luaExpr: String, originalExpr: String): Boolean {
        val L = session.handle
        val status = LuaNative.loadAndCall(L, "return $luaExpr", 1)
        if (status != 0) {
            val err = LuaNative.getError(L)
            LuaNative.pop(L, 1)
            throw ScriptEngineException("Guard evaluation failed: '$originalExpr' (Lua: $err)")
        }
        val result = LuaNative.toBoolean(L, -1)
        LuaNative.pop(L, 1)
        return result
    }

    private fun pushKotlinValue(L: Long, value: Any?) {
        when (value) {
            null -> LuaNative.pushNil(L)
            is LuaRef -> {
                if (value.originHandle != L) {
                    throw ScriptEngineException(
                        "Cross-session LuaRef rejected: registryKey=${value.registryKey} " +
                            "origin=0x${value.originHandle.toString(16)} " +
                            "target=0x${L.toString(16)}")
                }
                LuaNative.rawGetI(L, LuaNative.registryIndex(), value.registryKey.toLong())
            }
            is Boolean -> LuaNative.pushBoolean(L, value)
            is Int -> LuaNative.pushInteger(L, value.toLong())
            is Long -> LuaNative.pushInteger(L, value)
            is Double -> LuaNative.pushNumber(L, value)
            is Float -> LuaNative.pushNumber(L, value.toDouble())
            is String -> LuaNative.pushString(L, value)
            is List<*> -> {
                roomForAContainer(L)
                LuaNative.createTable(L, value.size, 0)
                for (i in value.indices) {
                    pushKotlinValue(L, value[i])
                    LuaNative.rawSetI(L, -2, (i + 1).toLong())
                }
            }
            is Map<*, *> -> {
                roomForAContainer(L)
                LuaNative.createTable(L, 0, value.size)
                for ((k, v) in value) {
                    pushKotlinValue(L, v)
                    LuaNative.setField(L, -2, k.toString())
                }
            }
            else -> LuaNative.pushString(L, value.toString())
        }
    }

    /**
     * The value at [index] as a Kotlin one, inside [standsIn] containers already.
     *
     * One that opens a container inside [Json.MAX_DEPTH] others, as one that
     * holds itself does, is refused ([VALUE_NESTS_TOO_DEEP], docs/adr/0246, D2).
     * [popAsKotlin] is the way in, since a refusal leaves the stack where it stood.
     */
    private fun luaToKotlin(L: Long, index: Int, standsIn: Int): Any? {
        if (LuaNative.isTable(L, index)) {
            if (standsIn >= Json.MAX_DEPTH) throw ScriptEngineException(VALUE_NESTS_TOO_DEEP)
            roomForAContainer(L)
        }
        return when {
            LuaNative.isNil(L, index) -> null
            LuaNative.isBoolean(L, index) -> LuaNative.toBoolean(L, index)
            // A string is asked about BEFORE a number, and by its type
            // rather than by `lua_isnumber`. Lua's `isnumber` answers true
            // for a string that could be converted to one, so the numeric
            // arms used to swallow strings: measured 2026-08-18, a DOM
            // attribute `count="2"` reached the datamodel as the number 2
            // on this backend and as the string "2" on the other six, and
            // a `cond` comparing it to "2" was false.
            LuaNative.type(L, index) == LuaNative.typeString() -> LuaNative.toJString(L, index)
            LuaNative.isInteger(L, index) -> LuaNative.toInteger(L, index)
            LuaNative.isNumber(L, index) -> LuaNative.toNumber(L, index)
            LuaNative.isTable(L, index) && LuaNative.getMetatable(L, index) ->
                metatabledTableToKotlin(L, index, standsIn)
            LuaNative.isTable(L, index) -> {
                val len = LuaNative.rawLen(L, index)
                if (len > 0) {
                    val list = mutableListOf<Any?>()
                    for (i in 1..len) {
                        LuaNative.rawGetI(L, index, i)
                        list.add(luaToKotlin(L, -1, standsIn + 1))
                        LuaNative.pop(L, 1)
                    }
                    list
                } else {
                    val map = mutableMapOf<String, Any?>()
                    LuaNative.pushNil(L)
                    val tableIndex = if (index < 0) index - 1 else index
                    while (LuaNative.next(L, tableIndex) != 0) {
                        val key = LuaNative.toJString(L, -2)
                        val value = luaToKotlin(L, -1, standsIn + 1)
                        if (key != null) map[key] = value
                        LuaNative.pop(L, 1)
                    }
                    map
                }
            }
            else -> null
        }
    }

    /**
     * A table with a metatable, read as the pairs a script's `pairs` walks.
     *
     * `_event` and `_ioprocessors` are bound as read-only views (§scxml-5.10,
     * `_scxml_bind_system` in the shared `ecma_semantics.lua`): the view's own
     * table is empty and every field is reached through its metatable, so the
     * raw `lua_next` walk the plain branch of [luaToKotlin] makes found none
     * of them, and a `namelist="_event"` reached the host as an empty object.
     * `pairs` honours the view's `__pairs`, and for a table whose metatable
     * has none (a DOM node, the `_NULL` sentinel) it is the same walk as
     * `lua_next`. The copy it fills has no metatable, so reading the copy
     * takes the plain branch; it stands where the table did, in [standsIn]
     * containers.
     */
    private fun metatabledTableToKotlin(L: Long, index: Int, standsIn: Int): Any? {
        LuaNative.pushValue(L, index)
        setGlobal(L, VIEW_SLOT)
        val status = LuaNative.loadAndCall(L, PLAIN_COPY_CHUNK, 1)
        if (status != 0) {
            val err = LuaNative.getError(L)
            LuaNative.pop(L, 1)
            throw ScriptEngineException("Reading a table through pairs failed: $err")
        }
        try {
            return luaToKotlin(L, -1, standsIn)
        } finally {
            LuaNative.pop(L, 1)
        }
    }

    /**
     * Set global [name] to the value at the top of the stack, and pop it.
     *
     * Every global this engine writes goes through here, the document's
     * (`<data id>`, a `<foreach>` item) and its own alike: the global table
     * refuses a system variable's name (§scxml-5.10), and the write is made in
     * a protected call, so the refusal is this engine's error and not a Lua
     * panic that ends the JVM.
     */
    private fun setGlobal(L: Long, name: String) {
        LuaNative.setGlobal(L, name)?.let { err ->
            throw ScriptEngineException("Cannot set '$name': $err")
        }
    }

    /**
     * §scxml-5.10, §scxml-B-2-8: bind the value at the top of the stack as
     * system variable [name], read-only, and pop it.
     *
     * Through the shared `_scxml_bind_system` and nothing else, as the C++
     * engine's `bindSystemVariable` does: `_event` and `_ioprocessors` become
     * views that refuse every write, and the value is held outside the global
     * table, whose metatable refuses an ordinary write of the name.
     */
    private fun bindSystemVariable(L: Long, name: String) {
        LuaNative.bindSystemVariable(L, name)?.let { err ->
            throw ScriptEngineException("Binding $name failed: $err")
        }
    }

    private fun pushField(L: Long, key: String, value: String) {
        LuaNative.pushString(L, value)
        LuaNative.setField(L, -2, key)
    }

    /** A field that may be blank: the empty string is bound as nil, anything else as itself. */
    private fun pushBlankableField(L: Long, key: String, value: String) {
        if (value.isEmpty()) {
            LuaNative.pushNil(L)
            LuaNative.setField(L, -2, key)
        } else {
            pushField(L, key, value)
        }
    }

    private fun isSimpleVariableName(name: String): Boolean {
        if (name.isEmpty()) return false
        if (!name[0].isLetter() && name[0] != '_') return false
        return name.all { it.isLetterOrDigit() || it == '_' }
    }

    private fun isLegalVariableName(name: String): Boolean {
        if (name.isEmpty()) return false
        if (name[0] == '\'' || name[0] == '"') return false
        if (!name[0].isLetter() && name[0] != '_' && name[0] != '$') return false
        return name.all { it.isLetterOrDigit() || it == '_' || it == '$' }
    }

    /**
     * §scxml-5.9: does this expression read a name ECMAScript would call
     * undeclared? JavaScript throws `ReferenceError`; Lua answers `nil`.
     *
     * ⚠ **Three questions, not one, and this asked only the second.** C++'s
     * `isUndeclaredIdentifier` (`sce/src/scripting/LuaEngine.cpp`) asks
     * whether the name is a Lua keyword, whether the session DECLARED it, and
     * whether it is a live Lua GLOBAL — undeclared only if all three say no.
     * This copy had the middle one and a hard-coded list standing in for the
     * third, so a name that exists in the interpreter but never went through
     * [setVariable] read as undeclared.
     *
     * That is not a corner. `executeScript` files nothing in `declaredVars` —
     * only [setVariable], [assign] and [executeForeach] do — so a document
     * whose `<script>` assigns `Var1 = 1` and then reads `Var1` got a
     * `ReferenceError` for a variable sitting in the global table. Two of the
     * shared table's cases are exactly that shape (`13.15.2 compound
     * assignment`, `14.7.4 the for statement`), and they were declared
     * divergences on BOTH routes into this engine — the rewriter's and the
     * frontend's — because the defect was never on that seam at all.
     *
     * The global lookup also RETIRES the list. Every non-keyword name it held
     * — `math`, `In`, `JSON`, `_scxml_truthy`, `Object` … — is registered as a
     * global by [registerBuiltins], so the interpreter already knew them and a
     * second copy of that knowledge could only drift. What a lookup cannot
     * answer is a keyword: `true`, `false` and `nil` are literals rather than
     * globals, so those stay, spelled as Lua's own keyword set the way C++
     * spells it.
     */
    private fun isUndeclaredSimpleVariable(luaExpr: String, session: Session): Boolean {
        val trimmed = luaExpr.trim()
        if (trimmed.isEmpty()) return false
        if (!isSimpleVariableName(trimmed)) return false
        if (trimmed.startsWith("_")) return false
        if (trimmed in LUA_KEYWORDS) return false
        if (trimmed in session.declaredVars) return false
        return !isLuaGlobal(session.handle, trimmed)
    }

    /** Whether @p name currently holds a non-nil value in the global table. */
    private fun isLuaGlobal(handle: Long, name: String): Boolean {
        LuaNative.getGlobal(handle, name)
        val present = !LuaNative.isNil(handle, -1)
        LuaNative.pop(handle, 1)
        return present
    }

    /**
     * §scxml-B-2-8-1: parse a raw data value as an XML DOM, as JSON, or as a
     * space-normalized string — those three readings and no fourth.
     *
     * C++ parity: `SCE::LuaEngine::setCurrentEvent`, which lost the same
     * fourth rung on the same day.
     *
     * Returns true if a value was pushed onto the Lua stack, false otherwise.
     */
    private fun parseDataValueInternal(L: Long, data: String): PayloadReading {
        // Step 1: XML detection
        val firstNonWs = data.indexOfFirst { !it.isWhitespace() }
        if (firstNonWs >= 0 && data[firstNonWs] == '<') {
            if (pushDOMObject(L, data)) return PayloadReading.Dom
        }

        // Step 2: JSON.parse via atomic chunk — cleanup guaranteed inside chunk
        //
        // There used to be a rung above this one — `loadAndCall("return " +
        // data)`, running the payload as this engine's own source language
        // before anything looked at it. §scxml-B-2-8-1 gives the payload three
        // readings and no fourth: XML becomes a DOM, JSON becomes the value,
        // anything else becomes a space-normalized string. The 2026-08-17 round
        // removed the rung from the four engines that had a test lane and left
        // it in the two that did not: this one and the C++ Lua engine.
        // Measured 2026-08-19, it still decided all three of the following
        // here:
        //
        //   * `2 + 3` from a host arrived as the number 5, and as the string
        //     "2 + 3" on this backend's OWN Rhino and QuickJS engines, which
        //     read the clause. One payload, two answers, from three engines
        //     behind one backend — and a generated machine takes its engine as
        //     a constructor argument, so which answer a document gets was the
        //     embedder's choice rather than the clause's.
        //   * a payload that is a call RAN, in the session's own globals.
        //     `_event.data` is the one field a document takes from outside
        //     itself.
        //   * the payload was read in whatever language the receiver happened
        //     to be built from.
        //
        // The sender ships JSON (§scxml-B-2-9), so the two rungs the clause
        // names are the two that are here.
        //
        // A text nested past what any runtime reads as JSON is not handed to
        // that reader: it is the text it is (docs/adr/0087, "Amendment
        // (2026-12-25)").
        if (!Json.nestsTooDeep(data)) {
            LuaNative.pushString(L, data)
            setGlobal(L, "__sce_tmp")
            val jsonStatus = LuaNative.loadAndCall(L,
                "local d = __sce_tmp; __sce_tmp = nil; if d then return _sce_engine.JSON.parse(d) end", 1)
            if (jsonStatus != 0) {
                LuaNative.pop(L, 1)
                LuaNative.pushNil(L); setGlobal(L, "__sce_tmp")
            } else if (!LuaNative.isNil(L, -1)) {
                return PayloadReading.Structured
            } else {
                LuaNative.pop(L, 1)
            }
        }

        // Step 3: Space-normalized string (W3C SCXML B.2, test 562)
        LuaNative.pushString(L, normalizeWhitespace(data))
        // Which of the two third-rung readings this is. The clause treats them
        // the same and a host does not: prose arriving as text is the ladder
        // working, and a payload that opened with a brace and would not parse
        // is a payload whose fields have just stopped existing. Only here is
        // that difference still visible, because only here was the structured
        // read attempted.
        return PayloadReading.ofText(data)
    }

    /**
     * §scxml-B-2-1 — push "the corresponding DOM structure" for [xmlContent].
     *
     * Built as one Lua expression and evaluated, the way the QuickJS
     * backend builds one JS expression: the raw stack API here has no
     * `lua_pushvalue`, so a child cannot be handed a reference to the
     * parent table while both are on the stack — and `parentNode` needs
     * exactly that. `__sce_dom_node` links the parents as it constructs.
     */
    private fun pushDOMObject(L: Long, xmlContent: String): Boolean {
        val document = SceXmlDom.parse(xmlContent) ?: return false
        val root = document.documentElement ?: return false
        val expression = "return __sce_dom_document(${nodeExpression(root)})"
        return LuaNative.loadAndCall(L, expression, 1) == 0
    }

    /**
     * One node as a Lua table constructor, children in document order.
     *
     * Whitespace-only text, comments and processing instructions are not
     * nodes: the cpp reference backend parses with pugixml's
     * `parse_default`, which omits `parse_ws_pcdata`, `parse_comments`
     * and `parse_pi`, and `javax.xml` keeps all three. While
     * `getElementsByTagName` was the only reader the difference could not
     * be seen — that call collects elements — and it decides every
     * traversal now that `childNodes` and `firstChild` are readable.
     */
    private fun nodeExpression(node: Node): String {
        val sb = StringBuilder()
        sb.append("__sce_dom_node({__type=").append(SceXmlDom.nodeType(node))
        sb.append(",__name=").append(luaStringLiteral(SceXmlDom.nodeName(node)))
        if (SceXmlDom.hasNodeValue(node)) {
            sb.append(",__value=").append(luaStringLiteral(node.nodeValue ?: ""))
        } else {
            sb.append(",__tagName=").append(luaStringLiteral(node.nodeName ?: ""))
            sb.append(",__attrs={")
            val attrs = node.attributes
            if (attrs != null) {
                for (i in 0 until attrs.length) {
                    if (i > 0) sb.append(",")
                    val attr = attrs.item(i)
                    sb.append("[").append(luaStringLiteral(attr.nodeName)).append("]=")
                        .append(luaStringLiteral(attr.nodeValue ?: ""))
                }
            }
            sb.append("}")
            val kids = SceXmlDom.children(node)
            if (kids.isNotEmpty()) {
                sb.append(",__kids={")
                for ((index, child) in kids.withIndex()) {
                    if (index > 0) sb.append(",")
                    sb.append(nodeExpression(child))
                }
                sb.append("}")
            }
        }
        sb.append("})")
        return sb.toString()
    }

    private fun luaStringLiteral(value: String): String {
        val sb = StringBuilder(value.length + 2)
        sb.append('"')
        for (c in value) {
            when (c) {
                '\\' -> sb.append("\\\\")
                '"' -> sb.append("\\\"")
                '\n' -> sb.append("\\n")
                '\r' -> sb.append("\\r")
                '\t' -> sb.append("\\t")
                else -> if (c.code < 0x20) sb.append("\\").append(c.code) else sb.append(c)
            }
        }
        sb.append('"')
        return sb.toString()
    }

    private fun normalizeWhitespace(data: String): String {
        val sb = StringBuilder(data.length)
        var inWhitespace = false
        var hasContent = false
        for (c in data) {
            if (c == ' ' || c == '\t' || c == '\r' || c == '\n') {
                if (hasContent && !inWhitespace) { sb.append(' '); inWhitespace = true }
            } else { sb.append(c); inWhitespace = false; hasContent = true }
        }
        if (sb.isNotEmpty() && sb.last() == ' ') sb.deleteCharAt(sb.length - 1)
        return sb.toString()
    }

    companion object {
        /**
         * Where to append the lowering census, or unset for no census at all.
         *
         * A system property rather than an environment variable because the
         * suite that reads it is a Gradle `Test` task, and a property is what
         * that task forwards deliberately (`systemProperty`) rather than by
         * inheriting whatever the shell happened to hold.
         */
        const val LOWERING_CENSUS_PROPERTY: String = "sce.lua.loweringCensus"

        // W3C SCXML B.2: Load canonical json_builtins.lua from resources (Single Source of Truth)
        // Shared with C++ (CMake header) and Rust (include_str!) — see ARCHITECTURE.md
        private val JSON_BUILTINS: String by lazy {
            LuaScriptEngine::class.java.getResourceAsStream("/scripting/json_builtins.lua")
                ?.bufferedReader()?.readText()
                ?: error("json_builtins.lua not found in resources — check Gradle copyJsonBuiltins task")
        }

        private fun loadJsonBuiltins(): String = JSON_BUILTINS

        // W3C SCXML B.2 operator semantics, copied into resources by the
        // Gradle `copyEcmaSemantics` task from the one shared source.
        private val ECMA_SEMANTICS: String by lazy {
            LuaScriptEngine::class.java.getResourceAsStream("/scripting/ecma_semantics.lua")
                ?.bufferedReader()?.readText()
                ?: error("ecma_semantics.lua not found in resources — check Gradle copyEcmaSemantics task")
        }

        private fun loadEcmaSemantics(): String = ECMA_SEMANTICS

        /** The global [metatabledTableToKotlin] hands its table to Lua through, cleared at once. */
        private const val VIEW_SLOT = "__sce_view"

        /**
         * The Lua stack one container of a crossing value takes, for
         * [roomForAContainer]: the table or the copy of a view, the key under way,
         * the member's value, and the three a protected write of a global takes.
         */
        private const val CONTAINER_SLOTS = 6

        /** A shallow copy of [VIEW_SLOT]'s table, walked with `pairs`. */
        private const val PLAIN_COPY_CHUNK =
            "local view = $VIEW_SLOT; $VIEW_SLOT = nil; local copy = {}; " +
                "for key, value in _sce_engine.pairs(view) do copy[key] = value end; return copy"

        /**
         * Lua's own keywords — the names a global lookup cannot answer for.
         *
         * This replaced a list that mixed keywords with globals (`math`,
         * `In`, `JSON`, `Object`, `_scxml_truthy` …). Those are registered by
         * [registerBuiltins], so the interpreter is the one place that knows
         * them and [isUndeclaredSimpleVariable] now asks it. `true`, `false`
         * and `nil` are literals rather than globals, and neither is `and` or
         * `end`, so the keyword set is what stays behind — the same 22 names
         * `SCE::isUndeclaredIdentifier` spells in C++, kept as one list rather
         * than the subset this engine happened to meet.
         */
        private val LUA_KEYWORDS = setOf(
            "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if",
            "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while"
        )

        // §scxml-B-2-1's DOM read surface — DOM Level 1 Core, not the two
        // calls the W3C IRP suite happens to read. `__index` is a function
        // because the surface is properties and `parentNode`/`childNodes`
        // point at each other: any eager materialisation of either walks
        // the tree until it runs out of stack.
        //
        // A document handle holds `__root` and answers the Node interface
        // as the document it is, while answering the Element vocabulary
        // for its document element — the delegation `getAttribute` and
        // `getTagName` have always performed.
        //
        // Lua's own library is read where ecma_semantics.lua, loaded before
        // this chunk, holds it: a document's variable is a global of the same
        // state under its id, and an id may be `table` or `rawget`.
        private val DOM_METATABLE_SETUP = """
            local rawget, rawset, setmetatable, table =
                _sce_engine.rawget, _sce_engine.rawset, _sce_engine.setmetatable, _sce_engine.table
            __sce_dom_mt = {}
            local ELEMENT, TEXT, CDATA, DOCUMENT = 1, 3, 4, 9
            local function resolve(self)
                local root = rawget(self, "__root")
                if root ~= nil then return root, true end
                return self, false
            end
            local function collectByTagName(node, tagName, result)
                local kids = rawget(node, "__kids")
                if not kids then return end
                for i = 1, #kids do
                    local kid = kids[i]
                    if rawget(kid, "__type") == ELEMENT then
                        if rawget(kid, "__tagName") == tagName then
                            result[#result+1] = kid
                        end
                        collectByTagName(kid, tagName, result)
                    end
                end
            end
            local function hasNodeValue(node)
                local t = rawget(node, "__type")
                return t == TEXT or t == CDATA
            end
            local function textContent(node)
                if hasNodeValue(node) then return rawget(node, "__value") or "" end
                local kids = rawget(node, "__kids")
                if not kids then return "" end
                local parts = {}
                for i = 1, #kids do parts[#parts+1] = textContent(kids[i]) end
                return table.concat(parts)
            end
            local function siblingOf(node, step)
                local parent = rawget(node, "__parent")
                if parent == nil then return nil end
                local kids = rawget(parent, "__kids")
                if not kids then return nil end
                for i = 1, #kids do
                    if kids[i] == node then return kids[i + step] end
                end
                return nil
            end
            local methods = {
                getElementsByTagName = function(self, tagName)
                    local node, isDocument = resolve(self)
                    local result = {}
                    -- A document matches its root inclusively, an element
                    -- only descends: DOM Level 1 Core 1.2's split.
                    if isDocument and rawget(node, "__tagName") == tagName then
                        result[1] = node
                    end
                    collectByTagName(node, tagName, result)
                    return result
                end,
                getAttribute = function(self, attrName)
                    local node = resolve(self)
                    local attrs = rawget(node, "__attrs")
                    if attrs then return attrs[attrName] or "" end
                    return ""
                end,
                hasAttribute = function(self, attrName)
                    local node = resolve(self)
                    local attrs = rawget(node, "__attrs")
                    return attrs ~= nil and attrs[attrName] ~= nil
                end,
                getTagName = function(self)
                    local node = resolve(self)
                    return rawget(node, "__tagName") or ""
                end,
                hasChildNodes = function(self)
                    local node, isDocument = resolve(self)
                    if isDocument then return true end
                    local kids = rawget(node, "__kids")
                    return kids ~= nil and #kids > 0
                end
            }
            __sce_dom_mt.__index = function(self, key)
                local method = methods[key]
                if method ~= nil then return method end
                local node, isDocument = resolve(self)
                if key == "nodeType" then
                    if isDocument then return DOCUMENT end
                    return rawget(node, "__type")
                elseif key == "nodeName" then
                    if isDocument then return "#document" end
                    return rawget(node, "__name")
                elseif key == "nodeValue" or key == "data" then
                    if isDocument or not hasNodeValue(node) then return nil end
                    return rawget(node, "__value")
                elseif key == "tagName" then
                    if not isDocument and hasNodeValue(node) then return nil end
                    return rawget(node, "__tagName")
                elseif key == "textContent" then
                    return textContent(node)
                elseif key == "childNodes" then
                    if isDocument then return { node } end
                    local kids = rawget(node, "__kids")
                    if kids == nil then return {} end
                    local copy = {}
                    for i = 1, #kids do copy[i] = kids[i] end
                    return copy
                elseif key == "firstChild" then
                    if isDocument then return node end
                    local kids = rawget(node, "__kids")
                    return kids and kids[1] or nil
                elseif key == "lastChild" then
                    if isDocument then return node end
                    local kids = rawget(node, "__kids")
                    return kids and kids[#kids] or nil
                elseif key == "nextSibling" then
                    if isDocument then return nil end
                    return siblingOf(node, 1)
                elseif key == "previousSibling" then
                    if isDocument then return nil end
                    return siblingOf(node, -1)
                elseif key == "parentNode" then
                    if isDocument then return nil end
                    local parent = rawget(node, "__parent")
                    -- The document element's parent is the document — DOM
                    -- Level 1 Core 1.3 — which is the handle the variable
                    -- already holds.
                    if parent == nil then return rawget(node, "__doc") end
                    return parent
                elseif key == "documentElement" then
                    -- Only the document handle carries this, which is how
                    -- a document tells the two kinds apart.
                    if isDocument then return node end
                    return nil
                end
                return nil
            end
            function __sce_dom_node(spec)
                setmetatable(spec, __sce_dom_mt)
                local kids = rawget(spec, "__kids")
                if kids then
                    for i = 1, #kids do rawset(kids[i], "__parent", spec) end
                end
                return spec
            end
            function __sce_dom_document(root)
                local doc = setmetatable({ __root = root }, __sce_dom_mt)
                rawset(root, "__doc", doc)
                return doc
            end
        """.trimIndent()
    }
}
