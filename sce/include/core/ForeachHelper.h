// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// This file is part of SCE (SCXML Core Engine).
//
// Dual Licensed:
// 1. AGPL-3.0 + Linking Exception: Free for unmodified use (see LICENSE-EXCEPTION.md)
// 2. Commercial: For modifications (contact newmassrael@gmail.com)
//
// Commercial License:
//   Individual: $100 cumulative
//   Enterprise: $500 cumulative
//   Contact: https://github.com/newmassrael
//
// Full terms: https://github.com/newmassrael/scxml-core-engine/blob/main/LICENSE

#ifndef SCE_CPP_CORE_FOREACH_HELPER_H
#define SCE_CPP_CORE_FOREACH_HELPER_H
#include "core/LogMacros.h"
#include "scripting/ScriptDialect.h"
#include "scripting/ScriptResultUtils.h"
#include <cstdint>
#include <optional>
#include <stdexcept>
#include <string>
#include <vector>

namespace SCE::Core {

/**
 * @brief How a <foreach> with a body ended, so its caller raises only the
 * errors that are the <foreach>'s own.
 *
 * §scxml-4.6 names the errors a <foreach> raises itself: an `array` that is not
 * an iterable collection, an `item` or `index` that cannot be declared. A body
 * element that fails has already raised its own error (§scxml-4.9), and a
 * second one from the <foreach> would be an event the document never caused.
 * Either way the block the <foreach> sits in ends.
 */
enum class ForeachOutcome {
    Completed,           ///< every iteration ran to its end
    CollectionRejected,  ///< the <foreach> failed on its own attributes; the caller raises
    BodyFailed,          ///< a body element failed and raised its own error; the caller raises nothing
};

/**
 * @brief Helper for §scxml-4.6 foreach loop variable handling
 *
 * Single Source of Truth for foreach variable setting logic shared between engines.
 * Ensures proper variable declaration and type preservation.
 *
 * @note All methods are templatized on JSEngineType to avoid concrete JSEngine
 * dependency. This keeps ForeachHelper usable from sce_core (header-only)
 * without pulling in scripting/JSEngine.h and its transitive dependencies
 * (QuickJS, threading, etc.). JSEngineType is deduced automatically at call sites.
 *
 * JSEngineType contract (satisfied by SCE::JSEngine):
 * - auto evaluateExpression(sessionId, expr).get() → result with isSuccess(), getInternalValue()
 * - auto executeScript(sessionId, script).get()    → result with isSuccess()
 * - static resultToStringArray(result, sessionId, expr) → std::vector<std::string>
 */
class ForeachHelper {
public:
    /**
     * @brief Sets a loop variable with proper §scxml-4.6 compliance
     *
     * Handles variable declaration and type preservation for foreach loop variables.
     * If the variable doesn't exist, it will be declared with 'var' keyword.
     * This is the Single Source of Truth for foreach variable setting logic,
     * shared between Interpreter and AOT engines.
     *
     * @tparam JSEngineType Script engine type (deduced from jsEngine argument)
     * @param jsEngine Reference to script engine instance
     * @param sessionId Script engine session ID
     * @param varName Variable name to set
     * @param value JavaScript literal value (e.g., "1", "undefined", "null")
     * @return true if successful, false otherwise
     */
    /**
     * @brief Validate that a variable name is a legal ECMAScript identifier
     * §scxml-B-2: Legal values for 'item' attribute are legal ECMAScript variable names
     */
    static inline bool isLegalVariableName(const std::string &name) {
        // §scxml-B-2-11: the legal values of 'item' are legal ECMAScript variable names.
        if (name.empty()) {
            return false;
        }
        // Must not be quoted (e.g., 'continue' or "continue")
        if (name.front() == '\'' || name.front() == '"') {
            return false;
        }
        // Must start with letter, underscore, or dollar sign
        if (!std::isalpha(name[0]) && name[0] != '_' && name[0] != '$') {
            return false;
        }
        // Must contain only alphanumeric, underscore, or dollar sign
        for (char c : name) {
            if (!std::isalnum(c) && c != '_' && c != '$') {
                return false;
            }
        }
        return true;
    }

    /**
     * @brief Set a loop variable directly from a ScriptValue (no string round-trip)
     *
     * §scxml-4.6: Preserves type information for objects, arrays, and all primitive types.
     */
    template <typename JSEngineType>
    static inline bool setLoopVariable(JSEngineType &jsEngine, const std::string &sessionId, const std::string &varName,
                                       const ScriptValue &value) {
        try {
            if (!isLegalVariableName(varName)) {
                SCE_LOG_ERROR("W3C FOREACH: Illegal variable name '{}'", varName);
                return false;
            }

            auto setResult = jsEngine.setVariable(sessionId, varName, value).get();
            if (!setResult.isSuccess()) {
                SCE_LOG_ERROR("Failed to set foreach variable '{}'", varName);
                return false;
            }

            SCE_LOG_DEBUG("Set foreach variable: {} (ScriptValue direct)", varName);
            return true;

        } catch (const std::exception &e) {
            SCE_LOG_ERROR("Exception setting foreach variable {}: {}", varName, e.what());
            return false;
        }
    }

    /**
     * @brief Set a loop variable from a string expression (evaluates then sets)
     *
     * Used for index variables and initial "undefined" declarations.
     */
    template <typename JSEngineType>
    static inline bool setLoopVariableFromExpr(JSEngineType &jsEngine, const std::string &sessionId,
                                               const std::string &varName, const ScriptSource &expr) {
        try {
            if (!isLegalVariableName(varName)) {
                SCE_LOG_ERROR("W3C FOREACH: Illegal variable name '{}'", varName);
                return false;
            }

            auto evalResult = jsEngine.evaluateExpression(sessionId, expr).get();
            if (evalResult.isSuccess()) {
                auto setResult = jsEngine.setVariable(sessionId, varName, evalResult.getInternalValue()).get();
                if (setResult.isSuccess()) {
                    SCE_LOG_DEBUG("Set foreach variable: {} = {}", varName, expr.source());
                    return true;
                }
            }

            // Fallback: try as string literal. The AUTHOR'S text is the literal
            // — an expression that would not evaluate becomes the string the
            // document wrote, not the string a lowering produced from it.
            auto setStrResult = jsEngine.setVariable(sessionId, varName, ScriptValue(expr.source())).get();
            if (!setStrResult.isSuccess()) {
                SCE_LOG_ERROR("Failed to set foreach variable {} = {}", varName, expr.source());
                return false;
            }
            return true;

        } catch (const std::exception &e) {
            SCE_LOG_ERROR("Exception setting foreach variable {}: {}", varName, e.what());
            return false;
        }
    }

    /**
     * @brief Evaluates a foreach array expression using script engine
     *
     * §scxml-4.6: The 'array' attribute must evaluate to an iterable collection,
     * specifically objects that satisfy instanceof(Array) in ECMAScript.
     * Non-array values (numbers, strings, booleans, objects) must raise error.execution.
     *
     * @tparam JSEngineType Script engine type (deduced from jsEngine argument)
     * @param jsEngine Reference to script engine instance
     * @param sessionId Script engine session ID
     * @param arrayExpr Array expression to evaluate (e.g., "Var3", "[1,2,3]")
     * @return std::optional<std::vector<ScriptValue>> Array element values, or std::nullopt on failure
     */
    template <typename JSEngineType>
    static inline std::optional<std::vector<ScriptValue>>
    evaluateForeachArray(JSEngineType &jsEngine, const std::string &sessionId, const ScriptSource &arrayExpr) {
        // §scxml-4.6: Array expression must be non-empty
        if (arrayExpr.text().empty()) {
            SCE_LOG_ERROR("Foreach array attribute is missing or empty");
            return std::nullopt;
        }

        auto arrayResult = jsEngine.evaluateExpression(sessionId, arrayExpr).get();

        if (!arrayResult.isSuccess()) {
            SCE_LOG_ERROR("Failed to evaluate array expression: {}", arrayExpr.source());
            return std::nullopt;
        }

        // §scxml-4.6: Validate that the value is an array
        // §scxml-B-2-11: under the ECMAScript data model iteration is guaranteed only
        // for objects satisfying instanceof(Array), which is the fallback probe below,
        // and an array is visited from index 0 to length-1.
        if (!arrayResult.isArray()) {
            // Empty Lua table converts to ScriptObject with no properties — treat as empty array
            const auto &val = arrayResult.getInternalValue();
            if (std::holds_alternative<std::shared_ptr<ScriptObject>>(val)) {
                auto obj = std::get<std::shared_ptr<ScriptObject>>(val);
                if (obj && obj->properties.empty()) {
                    return std::vector<ScriptValue>{};  // Empty array
                }
            }

            // The probe is composed through the dialect table, not spelled
            // inline: `instanceof Array` is ECMAScript, and this is one of the
            // two composition sites the GENERATED path actually reaches, so a
            // pre-lowered array expression would otherwise be wrapped in a
            // language it is not written in.
            auto arrayCheckResult =
                jsEngine.evaluateExpression(sessionId, ScriptDialect::isArray(jsEngine, arrayExpr)).get();
            if (!arrayCheckResult.isSuccess() || !std::holds_alternative<bool>(arrayCheckResult.getInternalValue()) ||
                !std::get<bool>(arrayCheckResult.getInternalValue())) {
                SCE_LOG_ERROR("Foreach array '{}' is not an iterable collection (W3C SCXML 4.6)", arrayExpr.source());
                return std::nullopt;
            }
        }

        // §scxml-4.6: Extract elements as ScriptValue directly (no string round-trip)
        return ScriptResultUtils::resultToScriptValueArray(arrayResult, &jsEngine, sessionId, arrayExpr);
    }

    /**
     * @brief Sets foreach iteration variables (item and optional index)
     *
     * Uses the shared setLoopVariable logic to ensure consistency between
     * Interpreter and AOT engines (ARCHITECTURE.md: Logic Commonization).
     *
     * @tparam JSEngineType Script engine type (deduced from jsEngine argument)
     * @param jsEngine Reference to script engine instance
     * @param sessionId Script engine session ID
     * @param itemVar Item variable name (e.g., "Var1")
     * @param itemValue Current iteration value (JavaScript literal)
     * @param indexVar Index variable name (empty string if not used)
     * @param indexValue Current iteration index
     * @return true if successful, false on failure
     */
    template <typename JSEngineType>
    static inline bool setForeachIterationVariables(JSEngineType &jsEngine, const std::string &sessionId,
                                                    const std::string &itemVar, const ScriptValue &itemValue,
                                                    const std::string &indexVar, size_t indexValue) {
        // Set item variable directly from ScriptValue (no string round-trip)
        if (!setLoopVariable(jsEngine, sessionId, itemVar, itemValue)) {
            SCE_LOG_ERROR("Failed to set foreach item variable: {}", itemVar);
            return false;
        }

        // Set index variable (if provided)
        if (!indexVar.empty()) {
            if (!setLoopVariable(jsEngine, sessionId, indexVar, ScriptValue(static_cast<int64_t>(indexValue)))) {
                SCE_LOG_ERROR("Failed to set foreach index variable: {}", indexVar);
                return false;
            }
        }
        return true;
    }

    /**
     * @brief Executes a foreach loop without iteration body (for variable declaration only)
     *
     * Used when foreach is used solely for declaring variables without executing actions
     * (§scxml-4.6 allows empty foreach for variable declaration)
     *
     * @tparam JSEngineType Script engine type (deduced from jsEngine argument)
     * @param jsEngine Reference to script engine instance
     * @param sessionId Script engine session ID
     * @param arrayExpr Array expression to evaluate
     * @param itemVar Item variable name
     * @param indexVar Index variable name (empty if not used)
     * @return true if successful, false on failure
     */
    template <typename JSEngineType>
    static inline bool executeForeachWithoutBody(JSEngineType &jsEngine, const std::string &sessionId,
                                                 const ScriptSource &arrayExpr, const std::string &itemVar,
                                                 const std::string &indexVar) {
        auto arrayValuesOpt = evaluateForeachArray(jsEngine, sessionId, arrayExpr);
        if (!arrayValuesOpt.has_value()) {
            return false;
        }
        auto &arrayValues = arrayValuesOpt.value();

        // §scxml-4.6: Declare item and index variables even for empty arrays
        if (!setLoopVariable(jsEngine, sessionId, itemVar, ScriptValue(ScriptUndefined{}))) {
            SCE_LOG_ERROR("Failed to declare foreach item variable: {}", itemVar);
            return false;
        }

        if (!indexVar.empty()) {
            if (!setLoopVariable(jsEngine, sessionId, indexVar, ScriptValue(ScriptUndefined{}))) {
                SCE_LOG_ERROR("Failed to declare foreach index variable: {}", indexVar);
                return false;
            }
        }

        for (size_t i = 0; i < arrayValues.size(); ++i) {
            if (!setForeachIterationVariables(jsEngine, sessionId, itemVar, arrayValues[i], indexVar, i)) {
                return false;
            }
        }
        return true;
    }

    /**
     * @brief Executes a foreach loop with custom action body and W3C 4.6 compliant error handling
     *
     * This is the Single Source of Truth for foreach error handling logic,
     * eliminating code duplication between Interpreter and AOT engines.
     *
     * §scxml-4.6 Compliance:
     * "If the evaluation of any child element of foreach causes an error,
     * the processor MUST cease execution of the foreach element and the block that contains it."
     *
     * @tparam JSEngineType Script engine type (deduced from jsEngine argument)
     * @tparam BodyFunc Callable type (lambda, function pointer, functor) that takes (size_t iteration)
     *                  and returns bool (true = continue, false = stop loop due to error)
     * @param jsEngine Reference to script engine instance
     * @param sessionId Script engine session ID
     * @param arrayExpr Array expression to evaluate (e.g., "Var3", "[1,2,3]")
     * @param itemVar Item variable name (e.g., "Var2")
     * @param indexVar Index variable name (empty string if not used)
     * @param executeBody Lambda/callable that executes iteration actions.
     *                    Return true to continue, false to stop loop (W3C 4.6 error handling);
     *                    false means the failing element has already raised its error.
     * @return Completed when every iteration ran; CollectionRejected when the
     *         collection or a loop variable failed, for the caller to raise;
     *         BodyFailed when the body stopped the loop, which raises nothing more.
     *
     * @example Interpreter Engine usage:
     * @code
     * ForeachOutcome outcome = ForeachHelper::executeForeachWithActions(
     *     jsEngine, sessionId, "myArray", "item", "index",
     *     [&](size_t i) {
     *         // Execute nested actions
     *         for (const auto& action : nestedActions) {
     *             if (!action->execute(context)) {
     *                 return false;  // Stop loop on error (W3C 4.6)
     *             }
     *         }
     *         return true;
     *     }
     * );
     * @endcode
     *
     * @example AOT Engine usage (generated code):
     * @code
     * ForeachOutcome outcome = ::SCE::Core::ForeachHelper::executeForeachWithActions(
     *     jsEngine, sessionId_.value(), "Var3", "Var2", "",
     *     [&](size_t i) {
     *         // Custom C++ generated code
     *         auto result = jsEngine.evaluateExpression(sessionId_.value(), "Var1 + 1").get();
     *         if (!result.isSuccess()) {
     *             SCE_LOG_ERROR("Expression evaluation failed");
     *             return false;  // Stop loop on error (W3C 4.6)
     *         }
     *         jsEngine.setVariable(sessionId_.value(), "Var1", result.getInternalValue());
     *         return true;
     *     }
     * );
     * @endcode
     */
    template <typename JSEngineType, typename BodyFunc>
    static inline ForeachOutcome executeForeachWithActions(JSEngineType &jsEngine, const std::string &sessionId,
                                                           const ScriptSource &arrayExpr, const std::string &itemVar,
                                                           const std::string &indexVar, BodyFunc &&executeBody) {
        // Evaluate array expression — returns ScriptValue elements directly (no string round-trip)
        auto arrayValuesOpt = evaluateForeachArray(jsEngine, sessionId, arrayExpr);
        if (!arrayValuesOpt.has_value()) {
            return ForeachOutcome::CollectionRejected;
        }
        auto &arrayValues = arrayValuesOpt.value();

        // §scxml-4.6: Declare item and index variables BEFORE iteration
        // §scxml-4.6.3: the processor declares 'item' — and 'index' when present — if
        // it is not already defined, iterates over a shallow copy of the collection,
        // and abandons the whole block when a nested action raises an error.
        if (!setLoopVariable(jsEngine, sessionId, itemVar, ScriptValue(ScriptUndefined{}))) {
            SCE_LOG_ERROR("Failed to declare foreach item variable: {}", itemVar);
            return ForeachOutcome::CollectionRejected;
        }

        if (!indexVar.empty()) {
            if (!setLoopVariable(jsEngine, sessionId, indexVar, ScriptValue(ScriptUndefined{}))) {
                SCE_LOG_ERROR("Failed to declare foreach index variable: {}", indexVar);
                return ForeachOutcome::CollectionRejected;
            }
        }

        // §scxml-4.6: Execute foreach loop with error handling
        for (size_t i = 0; i < arrayValues.size(); ++i) {
            if (!setForeachIterationVariables(jsEngine, sessionId, itemVar, arrayValues[i], indexVar, i)) {
                return ForeachOutcome::CollectionRejected;
            }

            // Execute body actions for this iteration
            // §scxml-4.6: If body returns false (error), stop loop execution
            if (!executeBody(i)) {
                SCE_LOG_DEBUG("Foreach loop stopped at iteration {} due to error (W3C SCXML 4.6)", i);
                return ForeachOutcome::BodyFailed;  // Single Source of Truth for W3C 4.6 compliance
            }
        }

        return ForeachOutcome::Completed;
    }
};

}  // namespace SCE::Core

#endif  // SCE_CPP_CORE_FOREACH_HELPER_H
