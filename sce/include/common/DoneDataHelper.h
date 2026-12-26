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

#ifndef SCE_CPP_COMMON_DONE_DATA_HELPER_H
#define SCE_CPP_COMMON_DONE_DATA_HELPER_H

#include "common/DoneDataValues.h"
#include "common/EventDataHelper.h"
#include "common/JsonText.h"
#include "scripting/IScriptEngine.h"
#include <functional>
#include <optional>
#include <sstream>
#include <string>
#include <utility>
#include <variant>
#include <vector>

namespace SCE {

/**
 * @brief Single Source of Truth for donedata evaluation (§scxml-5.5, 5.7)
 *
 * Shared by Interpreter engine and Static Code Generator to ensure Zero Duplication.
 *
 * §scxml-5.5: "In cases where the SCXML Processor generates a 'done' event upon
 * entry into the final state, it MUST evaluate the donedata elements param or content
 * children and place the resulting data in the _event.data field."
 *
 * §scxml-5.7: "If the processor cannot create an ECMAScript object for some reason,
 * the processor must place the error error.execution in the internal event queue."
 */
class DoneDataHelper : public DoneDataValues {
public:
    /**
     * @brief Evaluate donedata content expression to _event.data value
     *
     * §scxml-5.5: <content> sets the entire _event.data value
     *
     * @param jsEngine JSEngine instance for expression evaluation
     * @param sessionId Session ID for JSEngine context
     * @param contentExpr Content expression to evaluate
     * @param outEventData Output value (may be string, number, object)
     * @param onError Callback for error.execution events (optional)
     *
     * A failed evaluation queues error.execution through `onError` and leaves
     * the data empty; the done event is raised either way, so nothing is
     * returned.
     *
     * Usage:
     * ```cpp
     * // Interpreter engine (StateMachine.cpp)
     * std::string eventData;
     * DoneDataHelper::evaluateContent(jsEngine, sessionId, content, eventData,
     *     [this](const std::string& msg) { eventRaiser_->raiseEvent("error.execution", msg); });
     *
     * // Static Code Generator (generated code)
     * std::string eventData;
     * DoneDataHelper::evaluateContent(jsEngine, sessionId, "1+1", eventData,
     *     [&engine](const std::string& msg) { engine.raise(Event::Error_execution); });
     * ```
     */
    static void evaluateContent(IScriptEngine &jsEngine, const std::string &sessionId, const ScriptSource &contentExpr,
                                std::string &outEventData, std::function<void(const std::string &)> onError = nullptr,
                                std::optional<ScriptValue> *outTypedData = nullptr) {
        if (contentExpr.text().empty()) {
            outEventData = "";
            return;
        }

        // §scxml-5.5: Evaluate content as expression
        // §scxml-5.6.2: when 'expr' is present its result is the output of <content>;
        // if evaluating it errors, error.execution is queued and the value becomes the
        // empty string.
        auto future = jsEngine.evaluateExpression(sessionId, contentExpr);
        auto result = future.get();

        if (result.isSuccess()) {
            const auto &value = result.getInternalValue();
            // §scxml-5.5 + B.2: ship canonical JSON so the wire path
            // (mesh §mesh-9.6.2 wire-18) and the local fallback parse in
            // `EventRaiserImpl::raiseEventWithPriority` can round-trip
            // through `EventDataHelper::jsonStringToScriptValue`.
            // `scriptValueToJsonString` handles ScriptArray/ScriptObject
            // recursively, quoting strings and preserving numeric/bool
            // types — no `null`-then-falls-back-to-source-expression hack.
            outEventData = EventDataHelper::scriptValueToJsonString(value);

            // §scxml-5.5: Preserve typed data for engine-agnostic pipeline
            if (outTypedData) {
                *outTypedData = value;
            }
            return;
        }

        // §scxml-5.10: Raise error.execution event for expression evaluation failure
        if (onError) {
            onError(result.getErrorMessage());
        }

        // §scxml-5.5: Return empty data (not literal content) when evaluation fails
        outEventData = "";
    }

    /**
     * @brief Evaluate donedata params to JSON object
     *
     * §scxml-5.5: <param> elements create object with name:value pairs
     *
     * @param jsEngine JSEngine instance for expression evaluation
     * @param sessionId Session ID for JSEngine context
     * @param params Vector of (name, expr) pairs
     * @param outEventData Output JSON string (e.g., {"Var1":1}; `{}` when no
     *                     pair survives)
     * @param onError Callback for error.execution events (optional)
     *
     * §scxml-5.7: a pair whose location is not a valid location — an empty
     * one included — or whose expr fails queues error.execution through
     * `onError` and is ignored; every other pair is still evaluated, and the
     * done event is raised with the pairs that survive. Nothing is returned,
     * because no failure stops the done event.
     *
     * Usage:
     * ```cpp
     * // Interpreter engine
     * std::vector<std::pair<std::string, std::string>> params = {{"x", "1"}, {"y", "Var1"}};
     * std::string eventData;
     * DoneDataHelper::evaluateParams(jsEngine, sessionId, params, eventData,
     *     [this](const std::string& msg) { eventRaiser_->raiseEvent("error.execution", msg); });
     *
     * // Static Code Generator
     * std::vector<std::pair<std::string, std::string>> params = {{"Var1", "1"}};
     * std::string eventData;
     * DoneDataHelper::evaluateParams(jsEngine, sessionId, params, eventData,
     *     [&engine](const std::string& msg) { engine.raise(Event::Error_execution); });
     * ```
     */
    /// The pair is (param name, param expression). Only the second half crosses
    /// the boundary as text to evaluate; the name is a JSON key this helper
    /// writes itself and never hands to an engine.
    static void evaluateParams(IScriptEngine &jsEngine, const std::string &sessionId,
                               const std::vector<std::pair<std::string, ScriptSource>> &params,
                               std::string &outEventData, std::function<void(const std::string &)> onError = nullptr,
                               std::optional<ScriptValue> *outTypedData = nullptr) {
        if (params.empty()) {
            outEventData = "";
            return;
        }

        // §scxml-5.5: <param> elements create an object with name:value pairs,
        // and a typed ScriptObject beside it for the engine-agnostic pipeline
        ParamObject object(outTypedData != nullptr);

        for (const auto &param : params) {
            const std::string &paramName = param.first;
            const ScriptSource &paramExpr = param.second;

            // §scxml-5.7: an empty location refers to no location in the data
            // model — error.execution, and this pair is ignored like any other
            // that cannot be read.
            if (paramExpr.text().empty()) {
                if (onError) {
                    onError("Empty param location or expression: " + paramName);
                }
                continue;
            }

            // Evaluate param expression
            auto future = jsEngine.evaluateExpression(sessionId, paramExpr);
            auto result = future.get();

            if (result.isSuccess()) {
                // §scxml-5.7: Successfully evaluated param
                object.add(paramName, result.getInternalValue());
            } else {
                // §scxml-5.7: Invalid location or expression (runtime error)
                // Must raise error.execution and ignore this param, but continue with others
                if (onError) {
                    onError("Invalid param location or expression: " + paramName + " = " + paramExpr.source());
                }
                // Continue to next param without adding this one
            }
        }

        object.finish(outEventData, outTypedData);
    }
};

}  // namespace SCE

#endif  // SCE_CPP_COMMON_DONE_DATA_HELPER_H
