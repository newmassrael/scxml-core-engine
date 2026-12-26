// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#ifndef SCE_CPP_SCRIPTING_SCRIPT_RESULT_UTILS_H
#define SCE_CPP_SCRIPTING_SCRIPT_RESULT_UTILS_H

#include "ScriptResult.h"
#include "ScriptSource.h"
#include "common/JsonText.h"
#include "common/ScriptValueJson.h"
#include "common/ValueText.h"
#include <cstdint>
#include <optional>
#include <string>
#include <variant>
#include <vector>

namespace SCE {

class IScriptEngine;

/**
 * @brief Engine-agnostic result processing utilities for ScriptResult
 *
 * Extracted from JSEngine to break circular dependencies and enable
 * pluggable script engines. Uses ScriptResult's public API only (no friend access).
 */
namespace ScriptResultUtils {

/**
 * @brief Convert ScriptResult to boolean with W3C SCXML semantics
 * @param result Script engine execution result
 * @return Boolean value following ECMAScript truthy rules
 */
bool resultToBool(const ScriptResult &result);

/**
 * @brief The text of a value a native expression computed, with no script engine
 *
 * `ValueText::of` (common/ValueText.h), the one spelling a machine with no script
 * engine reaches without this header (docs/adr/0236, D4).
 */
inline std::string valueText(const ScriptValue &value) {
    return ValueText::of(value);
}

/**
 * @brief Convert ScriptResult to string with optional JSON.stringify fallback
 * @param result Script engine execution result
 * @param engine Optional engine for JSON.stringify (nullptr disables fallback)
 * @param sessionId Session ID for JSON.stringify evaluation
 * @param originalExpression Original expression for complex objects
 * @return String representation or error message
 */
std::string resultToString(const ScriptResult &result, IScriptEngine *engine = nullptr,
                           const std::string &sessionId = "", const ScriptSource &originalExpression = "");

/**
 * @brief Convert ScriptResult to string array for SCXML foreach actions
 * @param result Script engine evaluation result of array expression
 * @param engine Optional engine for element evaluation
 * @param sessionId Session for additional evaluation if needed
 * @param originalExpression Original expression for JSON.stringify fallback
 * @return Vector of string representations
 */
std::vector<std::string> resultToStringArray(const ScriptResult &result, IScriptEngine *engine = nullptr,
                                             const std::string &sessionId = "",
                                             const ScriptSource &originalExpression = "");

/**
 * @brief Extract ScriptValue array elements directly from ScriptResult
 *
 * Foreach array element extraction without string round-trip.
 * Preserves type information for objects, arrays, and all primitive types.
 * Falls back to engine evaluation for non-ScriptArray results.
 *
 * @param result Script engine evaluation result of array expression
 * @param engine Script engine for fallback evaluation
 * @param sessionId Session ID for fallback evaluation
 * @param originalExpression Original expression for fallback
 * @return Vector of ScriptValue elements, empty on failure
 */
std::vector<ScriptValue> resultToScriptValueArray(const ScriptResult &result, IScriptEngine *engine = nullptr,
                                                  const std::string &sessionId = "",
                                                  const ScriptSource &originalExpression = "");

/**
 * @brief Check if result represents successful operation
 * @param result Script engine execution result
 * @return true if operation succeeded
 */
bool isSuccess(const ScriptResult &result) noexcept;

/**
 * @brief Require successful result or throw exception
 * @param result Script engine result to validate
 * @param operation Operation context for error message
 * @throws std::runtime_error if result indicates failure
 */
void requireSuccess(const ScriptResult &result, const std::string &operation);

/**
 * @brief Extract typed value from ScriptResult safely
 * @tparam T Target type (bool, int64_t, double, std::string)
 * @param result Script engine execution result
 * @return Optional typed value (nullopt on type mismatch or failure)
 */
template <typename T> std::optional<T> resultToValue(const ScriptResult &result) {
    static_assert(std::is_same_v<T, bool> || std::is_same_v<T, int64_t> || std::is_same_v<T, double> ||
                      std::is_same_v<T, std::string>,
                  "Supported types: bool, int64_t, double, std::string");

    if (!result.isSuccess() || !std::holds_alternative<T>(result.getInternalValue())) {
        return std::nullopt;
    }
    return std::get<T>(result.getInternalValue());
}

}  // namespace ScriptResultUtils
}  // namespace SCE

#endif  // SCE_CPP_SCRIPTING_SCRIPT_RESULT_UTILS_H
