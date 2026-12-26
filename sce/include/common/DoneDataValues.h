// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE::DoneDataValues — the data of a done event, and of a `<send>` whose `<content>` is
// text, made from values a machine already holds (a final state's `<donedata>`): what a machine that
// runs no script engine calls, so it reaches no `scripting/` header (docs/adr/0236, D4).
// `DoneDataHelper` (common/DoneDataHelper.h) evaluates the same data through a script
// engine and writes it with the same object, so the two cannot differ in a byte.

#ifndef SCE_CPP_COMMON_DONE_DATA_VALUES_H
#define SCE_CPP_COMMON_DONE_DATA_VALUES_H

#include "common/EventDataHelper.h"
#include "common/JsonText.h"

#include <memory>
#include <optional>
#include <sstream>
#include <string>
#include <utility>
#include <vector>

namespace SCE {

class DoneDataValues {
protected:
    /// The object a done event's data is: the pairs that survived, in order, as
    /// the canonical JSON text of the wire and as the engine-agnostic typed
    /// value. One writer for the pairs an engine evaluated and the ones a
    /// generated machine computed itself, so the two cannot differ in a byte.
    class ParamObject {
    public:
        explicit ParamObject(bool typed) {
            json_ << "{";
            if (typed) {
                typed_ = std::make_shared<ScriptObject>();
            }
        }

        void add(const std::string &name, const ScriptValue &value) {
            if (!first_) {
                json_ << ",";
            }
            first_ = false;
            // §scxml-5.5, §scxml-B-2: the canonical JSON serializer, so nested
            // ScriptObject/ScriptArray param values round-trip through the
            // wire / local JSON-fallback paths identically to typedData.
            json_ << JsonText::quoted(name) << ":" << EventDataHelper::scriptValueToJsonString(value);
            if (typed_) {
                typed_->properties[name] = value;
            }
        }

        /// `{}` when no pair survived, and the typed value stored alongside.
        void finish(std::string &outEventData, std::optional<ScriptValue> *outTypedData) {
            json_ << "}";
            outEventData = json_.str();
            // §scxml-5.5: the typed data of the done.state event.
            if (outTypedData && typed_) {
                *outTypedData = typed_;
            }
        }

    private:
        std::ostringstream json_;
        std::shared_ptr<ScriptObject> typed_;
        bool first_ = true;
    };

public:
    /**
     * @brief Emit a literal `<content>` body as _event.data (§scxml-5.5)
     *
     * §scxml-5.5 specifies that when the `<content>` element has no
     * `expr` attribute, "the children are used as the content value".
     * No evaluation happens — the inline text is the value itself.
     *
     * This path is script-engine-free: it is linkable against `sce_base`
     * and is the SSoT consumed by both the interpreter engine and the
     * static code generator's literal branch (Zero Duplication).
     *
     * @param literal Inline text content from `<content>literal</content>`
     * @param outEventData _event.data output as a canonical JSON scalar so the
     *                     wire path (mesh §mesh-9.6.2 wire-18) and the local fallback
     *                     parse in `EventRaiserImpl::raiseEventWithPriority` —
     *                     which hydrates `typedData` via
     *                     `EventDataHelper::jsonStringToScriptValue` when typed
     *                     data is absent — see the same bytes they can round-trip.
     * @param outTypedData Optional typed pipeline — a `ScriptValue(string)`
     *                     is stored so downstream consumers that inspect
     *                     `typedData` observe a string-kind value.
     */
    static void emitContentLiteral(const std::string &literal, std::string &outEventData,
                                   std::optional<ScriptValue> *outTypedData = nullptr) {
        ScriptValue value{literal};
        outEventData = EventDataHelper::scriptValueToJsonString(value);
        if (outTypedData) {
            *outTypedData = std::move(value);
        }
    }

    /**
     * @brief Build the donedata object from values a generated machine computed
     *
     * §scxml-5.5: the same object `evaluateParams` makes, for a machine whose
     * `<param>`s were lowered to C++ at build time and so need no engine
     * (`datamodel="sce-static"`, SCE Accepted Subset §2.15). The machine passes
     * only the pairs that could be computed: §scxml-5.7.1 leaves out one that
     * could not, and the machine raises error.execution itself.
     *
     * @param values (param name, value) pairs, in document order
     * @param outEventData Output JSON string; `{}` when no pair survived
     * @param outTypedData Optional typed pipeline value, as `evaluateParams` stores
     */
    static void collectParams(const std::vector<std::pair<std::string, ScriptValue>> &values, std::string &outEventData,
                              std::optional<ScriptValue> *outTypedData = nullptr) {
        ParamObject object(outTypedData != nullptr);
        for (const auto &[name, value] : values) {
            object.add(name, value);
        }
        object.finish(outEventData, outTypedData);
    }
};

}  // namespace SCE

#endif  // SCE_CPP_COMMON_DONE_DATA_VALUES_H
