// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE::ValueText — the text a value is sent as by a `<param>`, a host-run `<invoke>` or a
// `<send>`'s `<content expr>` (docs/adr/0236, D4): one spelling with one definition, which a
// machine that runs no script engine reaches without `scripting/`, and which
// `ScriptResultUtils::valueText` calls for one that does.

#ifndef SCE_CPP_COMMON_VALUE_TEXT_H
#define SCE_CPP_COMMON_VALUE_TEXT_H

#include "SCXMLTypes.h"
#include "common/JsonText.h"
#include "common/ScriptValueJson.h"

#include <cstdint>
#include <optional>
#include <string>
#include <variant>

namespace SCE::ValueText {

/**
 * @brief The text of a scalar value, or nothing for one that is no scalar
 *
 * A string is itself, a number is its ECMAScript `String(value)`
 * (ARCHITECTURE.md, "JSON Number Text"), a truth value is `true` or `false`, and
 * `undefined` and `null` are the empty string (§scxml-C-1). An array or an object
 * is no scalar and returns nothing here; `of` writes it as its JSON text.
 *
 * Header-only on purpose. Generated code under `datamodel="sce-static"` carries
 * no script engine and its component links no SCE library: it is compiled with
 * the engine's headers and one runtime source. A native `<param>` value reaches
 * its text through here and not through `ScriptResultUtils::resultToString`, which
 * is compiled in `ScriptResultUtils.cpp` -- measured 2026-10-06, a component built
 * that way started and the platform's loader stopped it at once on the missing symbol.
 */
inline std::optional<std::string> scalar(const ScriptValue &value) {
    if (std::holds_alternative<std::string>(value)) {
        return std::get<std::string>(value);
    }
    if (std::holds_alternative<double>(value)) {
        // §scxml-B-1: the data model is ECMAScript, so a number's text is its
        // `String(value)` -- the one spelling every engine writes. Neither
        // iostream's spelling is it: `oss << nan` writes "nan", and the default
        // precision writes pi as `3.14159`.
        return JsonText::numberText(std::get<double>(value));
    }
    if (std::holds_alternative<int64_t>(value)) {
        return std::to_string(std::get<int64_t>(value));
    }
    if (std::holds_alternative<bool>(value)) {
        return std::string(std::get<bool>(value) ? "true" : "false");
    }
    if (std::holds_alternative<ScriptUndefined>(value) || std::holds_alternative<ScriptNull>(value)) {
        // §scxml-C-1: undefined evaluates to the empty string for target
        // expressions, so isUnreachableTarget() works across every script engine.
        return std::string();
    }
    return std::nullopt;
}

/**
 * @brief The text of a value a native expression computed, with no script engine
 *
 * `resultToString(ScriptResult::createSuccess(value))`, without the library: a scalar
 * as `scalar` writes it, and an array or an object as its JSON text, the one
 * `ScriptValueJson` writes and the event JSON a `<send>` carries is made of, so a
 * composed `<param>` (docs/adr/0086, section 5.2) carries the same value in a
 * BasicHTTP form or a host's text params as in `_event.data`.
 */
inline std::string of(const ScriptValue &value) {
    const auto text = scalar(value);
    return text ? *text : ScriptValueJson::text(value);
}

}  // namespace SCE::ValueText

#endif  // SCE_CPP_COMMON_VALUE_TEXT_H
