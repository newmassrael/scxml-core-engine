// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE Kotlin Runtime — what a script or expression is written in when it
// crosses into an engine.
//
// The Kotlin sibling of `sce/include/scripting/ScriptSource.h`, and deliberately
// the same shape: `docs/SCE_LUA_TRANSLATION_SEAM.md` argued the seam cannot be a
// one-string signature, C++ landed it on 2026-08-28, and a second spelling of
// the same idea would be two answers to one question.

package com.sce.runtime

/**
 * Which language a string handed to a script engine is written in.
 *
 * The spellings match the `script_engine_language` wire vocabulary
 * (`sce-build/crates/emit/src/manifest.rs`, `SCRIPT_ENGINE_LANGUAGES`) so the manifest a
 * host reads and the tag an engine is handed cannot drift into two names for
 * one answer. [wireName] is that spelling; the enum constants are Kotlin's.
 */
enum class ScriptLanguage(val wireName: String) {
    /**
     * The author's own text, as written in the SCXML document under
     * `datamodel="ecmascript"`. An engine that does not evaluate ECMAScript
     * must lower it (`sce-build`'s ECMAScript frontend) or refuse.
     */
    ECMAScript("ecmascript"),

    /**
     * Lua that `sce-build`'s ECMAScript frontend already produced, via the
     * `to_lua_*` filters. Nothing further is to be rewritten.
     */
    Lua("lua"),
}

/**
 * A script or expression crossing into an engine, with its language.
 *
 * **Two strings, not one.** [text] is what the engine evaluates; [source] is
 * the author's ECMAScript, which is what a diagnostic has to name. They are the
 * same string only when the engine is handed the author's own text.
 *
 * The pairing is not a formatting nicety. This backend's Lua engine runs its
 * undeclared-variable check on the *lowered* text and then builds
 * `ReferenceError: <expr> is not defined` from the *original* — and that
 * message travels out on `_event.data` of `error.execution`, so an entry point
 * that received only lowered Lua would name a language the author never wrote.
 *
 * There is deliberately **no one-argument `lua`**. A caller with no authored
 * ECMAScript to pass must pass the Lua twice, and thereby state that its
 * diagnostics will name Lua.
 *
 * Unlike C++ there is no implicit conversion from `String`: Kotlin has none to
 * give. The `String` overloads on [ScxmlScriptEngine] stay instead, and they
 * mean [ecmascript] — which is what every call site that predates this seam was
 * already saying. A site that SHOULD pass lowered Lua and forgets therefore
 * gets the author's text rewritten by the engine, which is today's behaviour:
 * a missed site stays *diverging* rather than becoming newly wrong, and the
 * ECMA-262 table is what still reports it.
 */
class ScriptSource private constructor(
    /** The language of [text]. */
    val language: ScriptLanguage,
    /** What the engine evaluates. */
    val text: String,
    /**
     * The author's ECMAScript, for every diagnostic and log line that names
     * the expression back to whoever wrote it.
     */
    val source: String,
) {
    companion object {
        /** The author's text, spelled out. */
        fun ecmascript(source: String): ScriptSource =
            ScriptSource(ScriptLanguage.ECMAScript, source, source)

        /**
         * Lua the build-time frontend already produced, paired with the
         * ECMAScript it was lowered from.
         */
        fun lua(lowered: String, source: String): ScriptSource =
            ScriptSource(ScriptLanguage.Lua, lowered, source)

        /**
         * A string known only at run time — a generated id, say — as the
         * right-hand side of an assignment in [language].
         *
         * §scxml-6.4.1: an `idlocation` receives an invoke's id, which exists
         * only once the invocation does, so the literal cannot be written by
         * the generator. One escaping serves both halves: a double-quoted
         * literal escaping backslash, quote, newline and carriage return reads
         * the same in Lua and in ECMAScript.
         */
        fun stringLiteral(value: String, language: ScriptLanguage): ScriptSource {
            val quoted = buildString(value.length + 2) {
                append('"')
                for (c in value) {
                    when (c) {
                        '\\' -> append("\\\\")
                        '"' -> append("\\\"")
                        '\n' -> append("\\n")
                        '\r' -> append("\\r")
                        else -> append(c)
                    }
                }
                append('"')
            }
            return when (language) {
                ScriptLanguage.Lua -> lua(quoted, quoted)
                ScriptLanguage.ECMAScript -> ecmascript(quoted)
            }
        }
    }

    override fun toString(): String = "ScriptSource(${language.wireName}, ${text})"
}

/**
 * The value expression of an `<assign>` as the operand of `=` in
 * `<location> = (<operand>)`: one trailing `;`, and the whitespace around it,
 * dropped.
 *
 * W3C's own corpus writes `expr="new testobject();"` (test 452), an author
 * copying a statement into an attribute that takes an expression, and
 * `sce-build`'s frontend accepts and drops that `;` when it parses an
 * expression (`ecmascript::parser::parse_expression`). Inside the parentheses
 * it would be a syntax error, in ECMAScript and in Lua alike. C++ applies the
 * same rule in `IScriptEngine::assignmentStatement`.
 */
fun assignmentOperand(expression: String): String {
    val trimmed = expression.trimEnd()
    return if (trimmed.endsWith(';')) trimmed.dropLast(1).trimEnd() else trimmed
}

/**
 * The ECMAScript an `<assign>` runs on an ECMAScript engine: the language's
 * own assignment, with the write made as strict code makes it and the value
 * computed as sloppy code computes it. C++ writes the same script
 * (`strictAssignmentScript` in `sce/src/scripting/JSEngineImpl.cpp`), and the
 * reasons are the same:
 *
 * - A write that does not take effect must fail, since the `<assign>` clause
 *   makes a value that is not a legal value for the location
 *   error.execution. Sloppy code ignores a write to a non-writable property,
 *   to an accessor with no setter and of a new key onto a non-extensible
 *   object; strict code throws for each, so the assignment is the body of a
 *   strict function.
 * - An unresolvable identifier is created as a global, as every engine of
 *   this data model creates it, where strict code would throw. It is told
 *   apart before anything runs, as ECMAScript resolves the left-hand side
 *   before the right: a property of the global object (`in` runs no getter)
 *   or a binding of the global lexical environment (reading one runs
 *   nothing). An unresolvable name is written onto the global object, in
 *   strict code too.
 * - The expression stays sloppy: it is an arrow written in the sloppy code
 *   that calls the strict function, evaluated exactly once, after the
 *   left-hand side and before the write. If it throws, nothing is written
 *   and no name is created.
 *
 * [expression] is the author's value expression; [assignmentOperand] is
 * applied here.
 */
fun strictEcmascriptAssignment(location: String, expression: String): String {
    val value = "(() => (\n${assignmentOperand(expression)}\n))"
    if (!isIdentifierReference(location)) {
        return "(function (__sce_assign_value) {\n\"use strict\";\n" +
            "$location = __sce_assign_value();\n})($value);"
    }
    val quoted = "\"$location\""
    return "(function (__sce_assign_global, __sce_assign_value) {\n\"use strict\";\n" +
        "var __sce_assign_bound = $quoted in __sce_assign_global;\n" +
        "if (!__sce_assign_bound) {\ntry {\n$location;\n__sce_assign_bound = true;\n" +
        "} catch (__sce_assign_unbound) {\n}\n}\n" +
        "if (__sce_assign_bound) {\n$location = __sce_assign_value();\n} else {\n" +
        "__sce_assign_global[$quoted] = __sce_assign_value();\n}\n" +
        "})(this, $value);"
}

/** Whether a location is an IdentifierReference: the one left-hand side that can be unresolvable. */
private fun isIdentifierReference(location: String): Boolean {
    fun isStart(c: Char) = c in 'a'..'z' || c in 'A'..'Z' || c == '_' || c == '$'
    if (location.isEmpty() || !isStart(location[0])) return false
    return location.drop(1).all { isStart(it) || it in '0'..'9' }
}
