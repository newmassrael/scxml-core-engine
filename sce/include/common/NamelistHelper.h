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
//   Pricing: contact newmassrael@gmail.com
//   Contact: https://github.com/newmassrael
//
// Full terms: https://github.com/newmassrael/scxml-core-engine/blob/main/LICENSE

#ifndef SCE_CPP_COMMON_NAMELIST_HELPER_H
#define SCE_CPP_COMMON_NAMELIST_HELPER_H

#include "scripting/ScriptResultUtils.h"
#include <map>
#include <sstream>
#include <string>
#include <variant>
#include <vector>

namespace SCE {

/**
 * @brief Helper functions for W3C SCXML namelist evaluation
 *
 * Single Source of Truth for namelist processing shared between:
 * - Interpreter engine (ActionExecutorImpl::executeSendAction)
 * - AOT engine (StaticCodeGenerator - generated send code)
 *
 * W3C SCXML References:
 * - C.1: Namelist attribute for event data population
 * - 6.2: Send element namelist evaluation
 * - Test 354: Namelist, param, and content event data
 *
 * ARCHITECTURE.md Compliance:
 * - Zero Duplication Principle (lines 493, 560-564)
 * - Single Source of Truth for §scxml-C-1 semantics
 * - Helper Function Pattern (lines 605-690)
 */
class NamelistHelper {
public:
    /**
     * @brief Evaluate namelist variables and populate params map
     *
     * Single Source of Truth for namelist evaluation (§scxml-C-1).
     * Parses space-separated variable names, evaluates each via JSEngine,
     * and stores results in params map for event data construction.
     *
     * §scxml-6.2: If evaluation of namelist variables produces an error,
     * the Processor MUST discard the message (raise error.execution).
     *
     * @tparam JSEngineType JSEngine type (SCE::JSEngine)
     * @tparam ErrorHandler Callable(const std::string& errorMsg) for error.execution
     *
     * @param jsEngine JSEngine instance for variable evaluation
     * @param sessionId Session identifier for JSEngine context
     * @param namelist Space-separated variable names (e.g., "var1 var2 var3")
     * @param params Output map for storing name-value pairs
     * @param errorHandler Callback to raise error.execution on failures
     *
     * @return true if successful, false if any variable evaluation failed
     *
     * @example Interpreter usage:
     * bool success = NamelistHelper::evaluateNamelist(
     *     jsEngine, sessionId, "var1 var2",
     *     evaluatedParams,
     *     [this, &sendId](const std::string& msg) {
     *         eventRaiser_->raiseEvent("error.execution", msg, sendId, false);
     *     }
     * );
     *
     * @example AOT usage (in send.jinja2):
     * bool success = ::SCE::NamelistHelper::evaluateNamelist(
     *     jsEngine, sessionId_.value(), "{{ action.namelist }}",
     *     params,
     *     [&engine](const std::string& msg) {
     *         SCE_LOG_ERROR("Failed to evaluate namelist: {}", msg);
     *         engine.raise(typename Engine::EventWithMetadata(Event::Error_execution));
     *     }
     * );
     */
    template <typename JSEngineType, typename ErrorHandler>
    static bool evaluateNamelist(JSEngineType &jsEngine, const std::string &sessionId, const std::string &namelist,
                                 std::map<std::string, std::vector<std::string>> &params, ErrorHandler errorHandler,
                                 std::map<std::string, std::vector<ScriptValue>> *outTypedParams = nullptr) {
        if (namelist.empty()) {
            return true;  // No namelist to evaluate
        }

        // §scxml-C-1: Parse space/tab/newline-separated variable names
        std::istringstream namelistStream(namelist);
        std::string varName;

        while (namelistStream >> varName) {
            // §scxml-6.2: Namelist variables must be declared in the datamodel.
            // Check existence first to bridge Lua's nil-for-undeclared semantic gap.
            // In JavaScript, accessing an undeclared variable throws ReferenceError;
            // in Lua, it silently returns nil. hasVariable() uses the declaredVars set.
            if (!jsEngine.hasVariable(sessionId, varName)) {
                std::string errorMsg = "Failed to evaluate namelist variable '" + varName + "': not defined";
                errorHandler(errorMsg);
                return false;
            }

            // Evaluate variable in JSEngine context
            auto varResult = jsEngine.getVariable(sessionId, varName).get();

            if (!ScriptResultUtils::isSuccess(varResult)) {
                // §scxml-6.2: Evaluation error → raise error.execution
                std::string errorMsg = "Failed to evaluate namelist variable '" + varName + "'";
                errorHandler(errorMsg);
                return false;  // Stop processing on first error
            }

            // Store variable value in params map
            std::string varValue = ScriptResultUtils::resultToString(varResult);
            params[varName].push_back(varValue);

            // §scxml-C-1: Preserve typed value for engine-agnostic ScriptValue pipeline
            if (outTypedParams) {
                // A vector per name, matching `params` above: the same normal
                // form a repeated `<param>` uses, so one rule covers both.
                (*outTypedParams)[varName].push_back(varResult.getInternalValue());
            }
        }

        return true;  // All variables evaluated successfully
    }
};

}  // namespace SCE

#endif  // SCE_CPP_COMMON_NAMELIST_HELPER_H
