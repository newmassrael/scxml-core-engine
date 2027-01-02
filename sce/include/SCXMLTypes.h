// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#ifndef SCE_CPP_SCXML_TYPES_H
#define SCE_CPP_SCXML_TYPES_H

#include "common/IOProcessorHelper.h"
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <unordered_map>
#include <variant>
#include <vector>

// Platform-specific API export macros, for a shared build of the engine: SCXML_ENGINE_EXPORTS while it is
// built, and on Windows SCXML_ENGINE_DLL in code that links it as a DLL. The libraries this project builds
// are static, and with them the macro is empty: a dllimport declaration against a static library leaves the
// linker an __imp_ symbol (a class's vtable, an out-of-line member) that no library defines, and makes the
// definition of an out-of-line member in the library itself an error.
#ifdef _WIN32
#if defined(SCXML_ENGINE_EXPORTS)
#define SCXML_API __declspec(dllexport)
#elif defined(SCXML_ENGINE_DLL)
#define SCXML_API __declspec(dllimport)
#else
#define SCXML_API
#endif
#else
#ifdef SCXML_ENGINE_EXPORTS
#define SCXML_API __attribute__((visibility("default")))
#else
#define SCXML_API
#endif
#endif

/**
 * @brief Forward declarations for complex types
 */
struct ScriptArray;
struct ScriptObject;

/**
 * @brief JavaScript null type for SCXML W3C compliance
 */
struct ScriptNull {};

/**
 * @brief JavaScript undefined type for SCXML W3C compliance
 */
struct ScriptUndefined {};

/**
 * @brief JavaScript value types for SCXML data model
 *
 * SCXML W3C Compliance: null and undefined are now distinct types
 * - ScriptUndefined: typeof returns "undefined"
 * - ScriptNull: typeof returns "object"
 */
using ScriptValue = std::variant<ScriptUndefined,               // undefined
                                 ScriptNull,                    // null
                                 bool,                          // boolean
                                 int64_t,                       // integer
                                 double,                        // number
                                 std::string,                   // string
                                 std::shared_ptr<ScriptArray>,  // array
                                 std::shared_ptr<ScriptObject>  // object
                                 >;

/**
 * @brief JavaScript array type
 */
struct ScriptArray {
    std::vector<ScriptValue> elements;

    ScriptArray() = default;

    explicit ScriptArray(std::initializer_list<ScriptValue> init) : elements(init) {}

    explicit ScriptArray(const std::vector<ScriptValue> &elems) : elements(elems) {}
};

/**
 * @brief JavaScript object type
 */
struct ScriptObject {
    std::unordered_map<std::string, ScriptValue> properties;

    ScriptObject() = default;

    explicit ScriptObject(std::initializer_list<std::pair<const std::string, ScriptValue>> init) : properties(init) {}

    explicit ScriptObject(const std::unordered_map<std::string, ScriptValue> &props) : properties(props) {}
};

namespace SCE {

/**
 * @brief JavaScript execution result
 */
struct SCXML_API ExecutionResult {
    bool success = false;
    ScriptValue value = ScriptUndefined{};
    std::string errorMessage;

    bool isSuccess() const {
        return success;
    }

    bool isError() const {
        return !success;
    }

    template <typename T> T getValue() const {
        if (std::holds_alternative<T>(value)) {
            return std::get<T>(value);
        }
        return T{};
    }

    std::string getValueAsString() const;
};

/**
 * @brief SCXML Event representation
 */
class SCXML_API Event {
public:
    // Defined here like every other member: this header sits below every
    // library tier, and a constructor defined in the interpreter's library
    // made each tier that builds an Event depend on the interpreter.
    explicit Event(const std::string &name, const std::string &type = "internal") : name_(name), type_(type) {}

    virtual ~Event() = default;

    const std::string &getName() const & {
        return name_;
    }

    const std::string &getName() const && = delete;

    const std::string &getType() const & {
        return type_;
    }

    const std::string &getType() const && = delete;

    const std::string &getSendId() const & {
        return sendId_;
    }

    const std::string &getSendId() const && = delete;

    const std::string &getOrigin() const & {
        return origin_;
    }

    const std::string &getOrigin() const && = delete;

    const std::string &getOriginType() const & {
        return originType_;
    }

    const std::string &getOriginType() const && = delete;

    const std::string &getInvokeId() const & {
        return invokeId_;
    }

    const std::string &getInvokeId() const && = delete;

    void setSendId(const std::string &sendId) {
        sendId_ = sendId;
    }

    void setOrigin(const std::string &origin) {
        origin_ = origin;
    }

    void setOriginType(const std::string &originType) {
        originType_ = originType;
    }

    void setInvokeId(const std::string &invokeId) {
        invokeId_ = invokeId;
    }

    // Event data management - Enhanced version with raw JSON support
    bool hasData() const {
        return typedData_.has_value() || rawJsonData_.has_value() || !dataString_.empty();
    }

    void setData(const std::string &data) {
        dataString_ = data;
    }

    void setDataFromString(const std::string &data) {
        dataString_ = data;
    }

    void setRawJsonData(const std::string &json) {
        rawJsonData_ = json;
    }

    std::string getDataAsString() const {
        if (rawJsonData_.has_value()) {
            return rawJsonData_.value();
        }
        return dataString_.empty() ? "null" : dataString_;
    }

    // §scxml-5.10: Typed event data for engine-agnostic consumption
    // When present, engines use this directly instead of parsing JSON strings.
    // Coexists with string data for backward compatibility and cross-process serialization.
    void setTypedData(const ScriptValue &data) {
        typedData_ = data;
    }

    bool hasTypedData() const {
        return typedData_.has_value();
    }

    const std::optional<ScriptValue> &getTypedData() const & {
        return typedData_;
    }

    const std::optional<ScriptValue> &getTypedData() const && = delete;

private:
    std::string name_;
    std::string type_;
    std::string sendId_;
    std::string origin_;
    std::string originType_;
    std::string invokeId_;
    std::string dataString_;
    mutable std::optional<std::string> rawJsonData_;  // Raw JSON storage
    std::optional<ScriptValue> typedData_;            // Typed data (engine-agnostic)
};

/**
 * @brief Session information
 */
struct SCXML_API SessionInfo {
    std::string sessionId;
    std::string parentSessionId;
    std::string sessionName;
    std::vector<IOProcessorDescriptor> ioProcessors;
    bool isActive = false;
};

}  // namespace SCE

#endif  // SCE_CPP_SCXML_TYPES_H
