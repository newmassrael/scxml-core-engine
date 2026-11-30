// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#include "events/InternalEventTarget.h"
#include "common/EventDataHelper.h"
#include "common/IOProcessorHelper.h"
#include "common/LogToLogger.h"
#include "common/SCXMLConstants.h"
#include "runtime/EventRaiserImpl.h"
#include "runtime/IEventRaiser.h"
#include <cstdint>
#include <future>
#include <sstream>

namespace SCE {

InternalEventTarget::InternalEventTarget(std::shared_ptr<IEventRaiser> eventRaiser, bool isExternal,
                                         const std::string &sessionId)
    : eventRaiser_(eventRaiser), isExternal_(isExternal), sessionId_(sessionId) {}

std::future<SendResult> InternalEventTarget::send(const EventDescriptor &event) {
    SCE_LOG_DEBUG("InternalEventTarget::send() - ENTRY: event='{}', target='{}'", event.eventName, event.target);

    SCE_LOG_DEBUG("InternalEventTarget: Processing event - sessionId='{}', event='{}', isExternal={}", event.sessionId,
                  event.eventName, isExternal_);

    std::promise<SendResult> promise;
    auto future = promise.get_future();

    try {
        // Validate event descriptor first
        auto validationErrors = event.validate();
        if (!validationErrors.empty()) {
            std::string errorMsg = "Event validation failed: ";
            for (const auto &error : validationErrors) {
                errorMsg += error + "; ";
            }
            promise.set_value(SendResult::error(errorMsg, SendResult::ErrorType::VALIDATION_ERROR));
            return future;
        }

        // Resolve event name (from expression if provided)
        std::string eventName = resolveEventName(event);
        if (eventName.empty()) {
            promise.set_value(
                SendResult::error("Failed to resolve event name", SendResult::ErrorType::VALIDATION_ERROR));
            return future;
        }

        // Build event data
        std::string eventData = event.payload();

        // SCXML "fire and forget": Queue event and return immediate success
        // EventRaiser uses async processing, so queueing success = operation success
        // W3C SCXML compliance: Use appropriate priority based on target type
        auto eventRaiserImpl = std::dynamic_pointer_cast<EventRaiserImpl>(eventRaiser_);
        bool queueSuccess = false;

        // §scxml-5.10 (test 253, 331, 336, 352, 372): an event this session
        // sends to an external queue — its own, or the session a session
        // target names — carries the pair the SCXML processor writes: its
        // canonical type and the sender's published location, with the
        // sender's id beside it (docs/adr/0090). A `#_internal` send puts an
        // internal event on the internal queue, whose origin the processor
        // leaves blank.
        Core::EventMetadata delivered(eventName, eventData);
        delivered.sendId = event.sendId;
        // docs/adr/0172, D3: a delayed send of this session's own carries the moment
        // it came due, which a turn running when it was released is held to.
        delivered.dueAt = event.dueAt;
        if (isExternal_) {
            delivered.origin = IOProcessorHelper::scxmlOriginOf(sessionId_);
            delivered.sender = sessionId_;
        }

        if (eventRaiserImpl) {
            // Use priority-aware method with sendid and origintype for W3C SCXML compliance (test 351)
            auto priority =
                isExternal_ ? EventRaiserImpl::EventPriority::EXTERNAL : EventRaiserImpl::EventPriority::INTERNAL;

            // Convert logicalExecuteTime to nanoseconds for FIFO preservation in MANUAL mode
            int64_t timestampNs = 0;
            if (event.logicalExecuteTime.count() > 0) {
                timestampNs = std::chrono::duration_cast<std::chrono::nanoseconds>(event.logicalExecuteTime).count();
            }

            SCE_LOG_DEBUG("InternalEventTarget::send() - Calling raiseEventWithPriority('{}', '{}', {}, "
                          "sender='{}', sendid='{}', logicalTime={}ms, timestampNs={})",
                          eventName, eventData, (isExternal_ ? "EXTERNAL" : "INTERNAL"), delivered.sender, event.sendId,
                          event.logicalExecuteTime.count(), timestampNs);
            // Build typed event data from typedParams if available (engine-agnostic pipeline)
            if (!event.typedParams.empty()) {
                delivered.typedData = EventDataHelper::buildScriptValueFromParams(event.typedParams);
            }
            queueSuccess = eventRaiserImpl->raiseEventWithPriority(std::move(delivered), priority, timestampNs);
        } else {
            // Fallback: a raiser of another kind queues the event by its sender
            SCE_LOG_DEBUG("InternalEventTarget::send() - Calling eventRaiser_->raiseEvent('{}', '{}', sendid='{}', "
                          "sender='{}')",
                          eventName, eventData, event.sendId, delivered.sender);
            queueSuccess = eventRaiser_->raiseEvent(delivered);
        }

        SCE_LOG_DEBUG("InternalEventTarget::send() - raiseEvent result: {}", queueSuccess);

        if (queueSuccess) {
            // Generate send ID for tracking (internal events get immediate IDs)
            std::string sendId = "internal_" + std::to_string(std::chrono::duration_cast<std::chrono::milliseconds>(
                                                                  std::chrono::steady_clock::now().time_since_epoch())
                                                                  .count());

            SCE_LOG_DEBUG("InternalEventTarget: Successfully sent internal event '{}' with sendId '{}'", eventName,
                          sendId);
            promise.set_value(SendResult::success(sendId));
        } else {
            // Only fails if EventRaiser is not ready (shutdown, etc.)
            SCE_LOG_ERROR("InternalEventTarget: Failed to queue internal event '{}' - EventRaiser not ready",
                          eventName);
            promise.set_value(
                SendResult::error("EventRaiser not ready for internal event", SendResult::ErrorType::INTERNAL_ERROR));
        }

    } catch (const std::exception &e) {
        SCE_LOG_ERROR("InternalEventTarget: Exception while sending event: {}", e.what());
        promise.set_value(
            SendResult::error("Exception: " + std::string(e.what()), SendResult::ErrorType::INTERNAL_ERROR));
    }

    return future;
}

std::string InternalEventTarget::getTargetType() const {
    return "internal";
}

bool InternalEventTarget::canHandle(const std::string &targetUri) const {
    return targetUri == "#_internal" || targetUri.empty() || targetUri == "_internal";
}

std::vector<std::string> InternalEventTarget::validate() const {
    std::vector<std::string> errors;

    if (!eventRaiser_) {
        errors.push_back("InternalEventTarget requires a valid EventRaiser");
    } else if (!eventRaiser_->isReady()) {
        errors.push_back("EventRaiser is not ready to handle events");
    }

    return errors;
}

std::string InternalEventTarget::getDebugInfo() const {
    std::ostringstream info;
    info << "InternalEventTarget{";
    info << "eventRaiser=" << (eventRaiser_ ? "valid" : "null");
    info << ", ready=" << (eventRaiser_ ? (eventRaiser_->isReady() ? "true" : "false") : "unknown");
    info << "}";
    return info.str();
}

std::string InternalEventTarget::resolveEventName(const EventDescriptor &event) const {
    // If eventExpr is provided, we would need to evaluate it through the ActionExecutor
    // For now, we'll support only literal event names
    if (!event.eventExpr.empty()) {
        SCE_LOG_WARN("InternalEventTarget: eventExpr not yet supported, using literal name");
    }

    return event.eventName;
}

}  // namespace SCE