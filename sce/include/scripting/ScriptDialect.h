// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#ifndef SCE_CPP_SCRIPTING_SCRIPT_DIALECT_H
#define SCE_CPP_SCRIPTING_SCRIPT_DIALECT_H

#include "scripting/IScriptEngine.h"
#include "scripting/ScriptSource.h"
#include <cstdint>
#include <string>

namespace SCE::ScriptDialect {

/**
 * @brief How a COMPOSED question is spelled in each language the seam admits.
 *
 * Some helpers do not only forward the author's expression — having got a
 * value back, they ask the engine a follow-up ABOUT it: is this an array, how
 * long is it, what is element `i`, what type is it, render it as JSON. Those
 * follow-ups are written in the engine's own language, and until the seam
 * existed there was only one language to write them in, so they were spelled
 * inline as ECMAScript.
 *
 * That is the trap this file exists to close. Under build-time lowering the
 * expression handed in is already Lua, and a wrapper composed as ECMAScript
 * around it — `x instanceof Array` — is neither language. It would not be a
 * translation bug the rewriter could catch either, because on a pre-lowered
 * path there is no rewriter left to catch it.
 *
 * Measured 2026-08-28 against the runtime this backend actually loads:
 *
 *   stringify   `JSON.stringify(x)`      `_sce_engine.JSON.stringify(x)`, the
 *                                        table `json_builtins.lua` makes, read
 *                                        where `ecma_semantics.lua` holds it
 *   isArray     `(x) instanceof Array`   `_isArray(x)`  (ecma_semantics:102)
 *   typeOf      `typeof (x)`             `_typeof(x)`   (ecma_semantics:78)
 *   lengthOf    `(x).length`             `#(x)` — an Array is stored here as
 *                                        a 1-based Lua sequence
 *   elementAt   `(x)[i]`                 `_scxml_index(x, i)` (…:248), which
 *                                        takes the 0-based i and shifts it
 *   temp bind   `var n = (x)`            `n = (x)` — Lua has no `var`, a
 *                                        bare assignment makes the global
 *
 * The first was the same text in both until the Lua runtime held `JSON` apart
 * from the variables (docs/adr/0213, step 5c), and it is the only one the
 * GENERATED C++ path reaches today (`resultToString`). The other five are on
 * `resultToStringArray` / `extractScriptValueArray`, which no template calls —
 * so they are spelled here not because they are urgent but because leaving one
 * ECMAScript-only composition behind is how the next reader concludes the
 * whole file is language-agnostic.
 *
 * The two that name an object of the language (`JSON`, `Array`) take the
 * engine they are asked of, and read the object where that engine holds it
 * (`IScriptEngine::heldLanguageObjects`): a document's variable is a global of
 * the same scope and may be named `JSON`, and QuickJS holds the objects as
 * `$SceEngine.JSON` and `$SceEngine.Array`, which no variable's id spells.
 * An ECMAScript question asked of the Lua engine is lowered, and the frontend
 * reads `JSON` where the Lua runtime holds it (`_sce_engine.JSON`), so that
 * engine answers no holder; Lua text composed here names `_sce_engine`
 * itself, as it names `_isArray`. No variable's id begins with `_`.
 *
 * ⚠ `elementAt` takes the index the CALLER counts in, which is 0-based in both
 * spellings: `_scxml_index` does the shift to Lua's 1-based storage itself. A
 * caller must not pre-shift, or the element moves twice — the same off-by-one
 * the seam exists to prevent, arriving by a different road.
 */

/// The object of the language named `object` as `engine` holds it: a member
/// of the name it answers, or the object's own name where it answers none.
inline std::string languageObject(const IScriptEngine &engine, const char *object) {
    const std::string held = engine.heldLanguageObjects();
    return held.empty() ? std::string(object) : held + "." + object;
}

/// `JSON.stringify(x)`, `JSON` read where `engine` holds it; in Lua, where
/// the Lua runtime holds it.
inline ScriptSource stringify(const IScriptEngine &engine, const ScriptSource &value) {
    ScriptSourceBuilder builder(value.language());
    if (value.language() == ScriptLanguage::Lua) {
        return builder.add("_sce_engine.JSON.stringify(").add(value).add(")").build();
    }
    const std::string json = languageObject(engine, "JSON") + ".stringify(";
    return builder.add(json.c_str()).add(value).add(")").build();
}

/// ECMA-262 13.10.2 `x instanceof Array`, `Array` read where `engine` holds it.
inline ScriptSource isArray(const IScriptEngine &engine, const ScriptSource &value) {
    ScriptSourceBuilder builder(value.language());
    if (value.language() == ScriptLanguage::Lua) {
        return builder.add("_isArray(").add(value).add(")").build();
    }
    const std::string array = ") instanceof " + languageObject(engine, "Array");
    return builder.add("(").add(value).add(array.c_str()).build();
}

/// ECMA-262 13.5.3 `typeof x`.
inline ScriptSource typeOf(const ScriptSource &value) {
    ScriptSourceBuilder builder(value.language());
    if (value.language() == ScriptLanguage::Lua) {
        return builder.add("_typeof(").add(value).add(")").build();
    }
    return builder.add("typeof (").add(value).add(")").build();
}

/// The array's length. `#` is Lua's, and an ECMAScript Array lives here as a
/// 1-based Lua sequence, so the two agree on the answer.
inline ScriptSource lengthOf(const ScriptSource &value) {
    ScriptSourceBuilder builder(value.language());
    if (value.language() == ScriptLanguage::Lua) {
        return builder.add("#(").add(value).add(")").build();
    }
    return builder.add("(").add(value).add(").length").build();
}

/// Element `index`, counted from 0 in BOTH spellings — see the warning above.
inline ScriptSource elementAt(const ScriptSource &value, int64_t index) {
    const std::string subscript = std::to_string(index);
    ScriptSourceBuilder builder(value.language());
    if (value.language() == ScriptLanguage::Lua) {
        return builder.add("_scxml_index(").add(value).add(", ").add(subscript.c_str()).add(")").build();
    }
    return builder.add("(").add(value).add(")[").add(subscript.c_str()).add("]").build();
}

/// Bind `name` to `value` for later statements in the same session. Lua has no
/// `var`; a bare assignment is how a global is made.
inline ScriptSource bindTemporary(const char *name, const ScriptSource &value) {
    ScriptSourceBuilder builder(value.language());
    if (value.language() != ScriptLanguage::Lua) {
        builder.add("var ");
    }
    return builder.add(name).add(" = (").add(value).add(")").build();
}

/// A name previously bound by [bindTemporary], as an expression in `language`.
inline ScriptSource temporary(const char *name, ScriptLanguage language) {
    return ScriptSourceBuilder(language).add(name).build();
}

}  // namespace SCE::ScriptDialect

#endif  // SCE_CPP_SCRIPTING_SCRIPT_DIALECT_H
