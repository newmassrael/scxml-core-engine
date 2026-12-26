// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#ifndef SCE_CPP_EVENTS_EVENT_DESCRIPTOR_H
#define SCE_CPP_EVENTS_EVENT_DESCRIPTOR_H

#include "SCXMLTypes.h"
#include <chrono>
#include <map>
#include <optional>
#include <string>
#include <vector>

namespace SCE {

/**
 * @brief Comprehensive event descriptor for SCXML event system
 *
 * Contains all information needed to send an event according to SCXML specification.
 * Supports both internal and external events with full parameter support.
 */
struct EventDescriptor {
    std::string eventName;                                   // Event name (required)
    std::string target = "#_internal";                       // Target URI (default: internal)
    std::string data;                                        // Event data payload
    std::string sendId;                                      // Unique send identifier
    std::string sessionId;                                   // Session ID that created this event (for cancellation)
    std::string type = "scxml";                              // Event type (scxml, platform, etc.)
    std::chrono::microseconds delay{0};                      // Delivery delay, to the microsecond it is read to
    std::map<std::string, std::vector<std::string>> params;  // Additional parameters (W3C: supports duplicate names)
    // Typed params preserving ScriptValue (engine-agnostic). A VECTOR per
    // name, like `params` beside it and for the same reason: the `<send>`
    // clause lets a name repeat, and holding one value per name meant the second
    // `<param name="d"/>` erased the first's type — the payload then fell back
    // to the stringified pair, so `_event.data.d[0] === 1` read false for a
    // document that had sent the Number 1 (measured 2026-08-16).
    std::map<std::string, std::vector<ScriptValue>> typedParams;
    std::string content;  // The output of <content> (§scxml-5.6.2)

    // Logical execution time for MANUAL mode FIFO preservation (visualizer stepping)
    std::chrono::microseconds logicalExecuteTime{0};  // Scheduled logical time (0 = not set, use current time)

    // Evaluation expressions (for dynamic values)
    std::string eventExpr;   // Dynamic event name expression
    std::string targetExpr;  // Dynamic target expression
    std::string delayExpr;   // Dynamic delay expression

    // docs/adr/0172, D3: the moment a delayed send comes due, on the clock of the
    // scheduler that arms it (`IEventScheduler::now`), for a sender that counts the
    // delay from an instant of its own and not from the moment the send is armed:
    // the Interpreter's turn, which reads that clock once as it opens, so two sends
    // of one turn come due in the order of their delays however late the host
    // reached the second. A moment already passed comes due at once, still ordered
    // by it. Empty for a delay counted from the moment it is armed. In the
    // microseconds that clock counts (docs/adr/0134).
    std::optional<std::chrono::microseconds> dueAt;

    /**
     * @brief Check if this is an internal event
     * @return true if target indicates internal delivery
     */
    bool isInternal() const {
        return target == "#_internal" || target.empty();
    }

    /**
     * @brief Check if this is a delayed event
     * @return true if delay is greater than zero
     */
    bool isDelayed() const {
        return delay.count() > 0;
    }

    /**
     * @brief The data this message carries to whichever session receives it
     *
     * §scxml-5.6.2 + 5.10: one rule for every SCXML-processor target. It
     * was a private method of the internal target, so an event sent to
     * `#_parent` or to `#_<invokeid>` dropped its `<content>` and arrived
     * with no data while the same send to this session carried it.
     *
     * @return The `_event.data` payload, as JSON text
     */
    std::string payload() const;

    /**
     * @brief Validate event descriptor
     * @return Vector of validation errors (empty if valid)
     */
    std::vector<std::string> validate() const {
        std::vector<std::string> errors;

        if (eventName.empty() && eventExpr.empty()) {
            errors.push_back("Event must have either name or eventexpr");
        }

        if (!eventName.empty() && !eventExpr.empty()) {
            errors.push_back("Event cannot have both name and eventexpr");
        }

        if (delay.count() < 0) {
            errors.push_back("Delay cannot be negative");
        }

        return errors;
    }
};

/**
 * @brief Result of event sending operation
 */
struct SendResult {
    bool isSuccess = false;
    std::string sendId;        // Assigned send ID (if successful)
    std::string errorMessage;  // Error description (if failed)

    // HTTP response event data (for WASM compatibility)
    // WASM requires parsing HTTP response body to extract event information
    std::optional<std::string> responseEventName;  // Event name from HTTP response JSON
    std::optional<std::string> responseEventData;  // Event data from HTTP response JSON

    enum class ErrorType {
        NONE,
        VALIDATION_ERROR,
        TARGET_NOT_FOUND,
        /// The host wired nothing that serves the target (a Mesh peer with no
        /// Mesh router registered): a configuration fault of the host, which
        /// raises error.execution as a host-served send with no handler does
        /// (SCE_MESH.md, Errors), not error.communication.
        NOT_CONFIGURED,
        NETWORK_ERROR,
        TIMEOUT,
        CANCELLED,
        INTERNAL_ERROR
    } errorType = ErrorType::NONE;

    /**
     * @brief Create successful result
     * @param assignedSendId Send ID assigned to the event
     * @return Success result
     */
    static SendResult success(const std::string &assignedSendId) {
        SendResult result;
        result.isSuccess = true;
        result.sendId = assignedSendId;
        return result;
    }

    /**
     * @brief Create error result
     * @param error Error message
     * @param type Error type
     * @return Error result
     */
    static SendResult error(const std::string &error, ErrorType type = ErrorType::INTERNAL_ERROR) {
        SendResult result;
        result.isSuccess = false;
        result.errorMessage = error;
        result.errorType = type;
        return result;
    }
};

}  // namespace SCE

#endif  // SCE_CPP_EVENTS_EVENT_DESCRIPTOR_H
