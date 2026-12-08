// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#include "events/EventDispatcherImpl.h"
#include "common/LogToLogger.h"
#include "common/SendHelper.h"
#include "common/StringUtils.h"
#include "events/EventRaiserService.h"
#include "events/HeldUntilItsTurnTarget.h"
#include "events/UndeliveredSendReport.h"
#include "runtime/IEventRaiser.h"
#include <sstream>
#include <stdexcept>

namespace SCE {

namespace {

/**
 * §scxml-C-1: "If the SCXML Processor cannot dispatch the event to the
 * target, it MUST place the error error.communication on the internal event
 * queue of the session that attempted to send the event."
 *
 * For a delayed send the dispatch is the delivery at the end of the delay, so
 * that is where a target found missing is reported — the rule
 * `ActionExecutorImpl::executeSendAction` applies to an immediate send's
 * `TARGET_NOT_FOUND`, applied when the attempt is actually made. The one place
 * every delayed send passes through is here, which is why it is a decorator
 * the dispatcher schedules rather than a line in the scheduler's callback:
 * each host installs its own callback, and a rule there would be one copy per
 * host. A sending session that has itself ended hears nothing; there is no
 * queue left to report to.
 */
class DispatchReportingTarget : public IEventTarget {
public:
    explicit DispatchReportingTarget(std::shared_ptr<IEventTarget> inner) : inner_(std::move(inner)) {}

    std::future<SendResult> send(const EventDescriptor &event) override {
        auto delivered = inner_->send(event).get();
        // A target found and not reached (a BasicHTTP POST that never reached
        // its server) is reported as a missing one is, by the one reading of
        // why a send failed (UndeliveredSendReport.h).
        const std::optional<Common::ErrorReason> reason =
            delivered.isSuccess ? std::optional<Common::ErrorReason>{} : errorReasonForFailedSend(delivered.errorType);
        if (reason) {
            if (auto sender = EventRaiserService::getInstance().getEventRaiser(event.sessionId)) {
                sender->raiseError(*reason, delivered.errorMessage, event.sendId);
            }
        }
        std::promise<SendResult> reported;
        reported.set_value(std::move(delivered));
        return reported.get_future();
    }

    std::string getTargetType() const override {
        return inner_->getTargetType();
    }

    bool canHandle(const std::string &targetUri) const override {
        return inner_->canHandle(targetUri);
    }

    std::vector<std::string> validate() const override {
        return inner_->validate();
    }

    std::string getDebugInfo() const override {
        return inner_->getDebugInfo();
    }

private:
    std::shared_ptr<IEventTarget> inner_;
};

}  // namespace

EventDispatcherImpl::EventDispatcherImpl(std::shared_ptr<IEventScheduler> scheduler,
                                         std::shared_ptr<IEventTargetFactory> targetFactory)
    : scheduler_(std::move(scheduler)), targetFactory_(std::move(targetFactory)) {
    if (!scheduler_) {
        throw std::invalid_argument("EventDispatcherImpl requires a valid scheduler");
    }

    if (!targetFactory_) {
        throw std::invalid_argument("EventDispatcherImpl requires a valid target factory");
    }

    SCE_LOG_DEBUG("Dispatcher created with scheduler and target factory");
}

std::future<SendResult> EventDispatcherImpl::sendEvent(const EventDescriptor &event) {
    try {
        // Create appropriate target for the event
        auto target = targetFactory_->createTarget(event.target, event.sessionId);
        if (!target) {
            std::promise<SendResult> errorPromise;
            // A Mesh peer the factory holds no router for is a fault of how the
            // host was set up, not of the address: error.execution, where a
            // session that does not exist is error.communication. Told apart here,
            // before a delay, so a delayed send is refused when it is made.
            const bool unrouted = SendHelper::isMeshTarget(event.target);
            errorPromise.set_value(SendResult::error(
                (unrouted ? "No Mesh router is registered for target: " : "Failed to create target for: ") +
                    event.target,
                unrouted ? SendResult::ErrorType::NOT_CONFIGURED : SendResult::ErrorType::TARGET_NOT_FOUND));
            return errorPromise.get_future();
        }

        // W3C SCXML Test 230: Platform events (done.*, error.*) must be queued
        // to prevent nested processing issues when child completes during parent transition
        bool isPlatform = isPlatformEvent(event.eventName);

        // Check if this is a delayed event or platform event that needs queueing
        if (event.delay.count() > 0 || isPlatform) {
            auto effectiveDelay = event.delay;
            if (isPlatform && effectiveDelay.count() == 0) {
                // Platform events queue immediately (0ms) to prevent nested processing
                effectiveDelay = std::chrono::microseconds(0);
                SCE_LOG_DEBUG("Platform event '{}' queued immediately (0ms)", event.eventName);
            }

            SCE_LOG_DEBUG("Scheduling delayed event '{}' with {}us delay in session '{}' (sendId: '{}')",
                          event.eventName, effectiveDelay.count(), event.sessionId, event.sendId);

            // Schedule the event for delayed execution. A delayed send's
            // dispatch happens when it fires, so that is where a missing
            // target is reported (§scxml-C-1). A platform event's sender
            // is the engine, not a document, and is left as it was.
            std::shared_ptr<IEventTarget> scheduledTarget =
                isPlatform ? target : std::make_shared<DispatchReportingTarget>(target);
            // docs/adr/0172, D3: a document's delayed send reaches its target, whichever
            // it is, in a turn of the sending session whose reading is past the moment it
            // came due, as on a generated engine; one that comes due while a turn of the
            // sender runs is held for the next.
            if (!isPlatform && EventRaiserService::isInitialized()) {
                scheduledTarget = std::make_shared<HeldUntilItsTurnTarget>(
                    scheduledTarget, EventRaiserService::getInstance().getEventRaiser(event.sessionId));
            }
            auto sendIdFuture =
                scheduler_->scheduleEvent(event, effectiveDelay, scheduledTarget, event.sendId, event.sessionId);

            // Convert sendId future to SendResult future synchronously (no thread creation)
            std::promise<SendResult> resultPromise;
            try {
                std::string assignedSendId = sendIdFuture.get();
                resultPromise.set_value(SendResult::success(assignedSendId));
            } catch (const std::exception &e) {
                resultPromise.set_value(SendResult::error("Failed to schedule event: " + std::string(e.what()),
                                                          SendResult::ErrorType::INTERNAL_ERROR));
            }
            return resultPromise.get_future();
        } else {
            // Execute immediately
            SCE_LOG_DEBUG("Executing immediate event '{}'", event.eventName);
            return executeEventImmediately(event, target);
        }

    } catch (const std::exception &e) {
        SCE_LOG_ERROR("Error sending event '{}': {}", event.eventName, e.what());
        std::promise<SendResult> errorPromise;
        errorPromise.set_value(
            SendResult::error("Failed to send event: " + std::string(e.what()), SendResult::ErrorType::INTERNAL_ERROR));
        return errorPromise.get_future();
    }
}

bool EventDispatcherImpl::cancelEvent(const std::string &sendId, const std::string &sessionId) {
    if (sendId.empty()) {
        SCE_LOG_WARN("Cannot cancel event with empty sendId");
        return false;
    }

    SCE_LOG_DEBUG("EventDispatcherImpl: Cancelling event with sendId: {}", sendId);
    return scheduler_->cancelEvent(sendId, sessionId);
}

std::future<SendResult> EventDispatcherImpl::sendEventDelayed(const EventDescriptor &event,
                                                              std::chrono::microseconds delay) {
    // This is handled by the main sendEvent method based on the delay in the event descriptor
    EventDescriptor delayedEvent = event;
    delayedEvent.delay = delay;
    return sendEvent(delayedEvent);
}

bool EventDispatcherImpl::isEventPending(const std::string &sendId) const {
    return scheduler_->hasEvent(sendId);
}

std::string EventDispatcherImpl::getStatistics() const {
    size_t pendingCount = scheduler_->getScheduledEventCount();
    bool isRunning = scheduler_->isRunning();

    std::ostringstream stats;
    stats << "EventDispatcher Status: " << (isRunning ? "Running" : "Stopped") << ", Pending Events: " << pendingCount;
    return stats.str();
}

void EventDispatcherImpl::shutdown() {
    SCE_LOG_DEBUG("EventDispatcherImpl: Shutting down dispatcher");

    if (scheduler_) {
        scheduler_->shutdown(true);
    }

    SCE_LOG_DEBUG("EventDispatcherImpl: Dispatcher shutdown complete");
}

size_t EventDispatcherImpl::cancelEventsForSession(const std::string &sessionId) {
    SCE_LOG_DEBUG("EventDispatcherImpl: Cancelling all events for session: {}", sessionId);

    // §scxml-6.2: Cancel all scheduled events for the specified session
    if (scheduler_) {
        return scheduler_->cancelEventsForSession(sessionId);
    }

    SCE_LOG_WARN("EventDispatcherImpl: No scheduler available for session event cancellation");
    return 0;
}

std::future<SendResult> EventDispatcherImpl::executeEventImmediately(const EventDescriptor &event,
                                                                     std::shared_ptr<IEventTarget> target) {
    try {
        SCE_LOG_DEBUG("EventDispatcherImpl: Executing immediate event '{}' to target '{}'", event.eventName,
                      event.target);

        // Validate target before sending
        if (!target) {
            SCE_LOG_ERROR("EventDispatcherImpl: Target is null for event '{}'", event.eventName);
            std::promise<SendResult> errorPromise;
            errorPromise.set_value(SendResult::error("Target is null", SendResult::ErrorType::TARGET_NOT_FOUND));
            return errorPromise.get_future();
        }

        SCE_LOG_DEBUG("EventDispatcherImpl: Calling target->send() for event '{}' with target type: {}",
                      event.eventName, target->getTargetType());

        // Execute the event directly on the target
        auto resultFuture = target->send(event);

        SCE_LOG_DEBUG("EventDispatcherImpl: target->send() called successfully for event '{}'", event.eventName);
        return resultFuture;

    } catch (const std::exception &e) {
        SCE_LOG_ERROR("EventDispatcherImpl: Error executing immediate event '{}': {}", event.eventName, e.what());

        std::promise<SendResult> errorPromise;
        errorPromise.set_value(SendResult::error("Failed to execute immediate event: " + std::string(e.what()),
                                                 SendResult::ErrorType::INTERNAL_ERROR));
        return errorPromise.get_future();
    }
}

std::future<SendResult> EventDispatcherImpl::onScheduledEventExecution(const EventDescriptor &event,
                                                                       std::shared_ptr<IEventTarget> target,
                                                                       const std::string &sendId) {
    try {
        SCE_LOG_DEBUG("EventDispatcherImpl: Executing scheduled event '{}' with sendId '{}'", event.eventName, sendId);

        // Execute the scheduled event on the target
        auto resultFuture = target->send(event);

        // §scxml-6.2: Synchronous scheduled event execution (WASM memory leak prevention)
        // Process result synchronously to ensure thread cleanup
        std::promise<SendResult> wrappedPromise;
        try {
            auto result = resultFuture.get();
            if (result.isSuccess) {
                SCE_LOG_DEBUG("EventDispatcherImpl: Scheduled event '{}' with sendId '{}' executed successfully",
                              event.eventName, sendId);
            } else {
                SCE_LOG_WARN("EventDispatcherImpl: Scheduled event '{}' with sendId '{}' failed: {}", event.eventName,
                             sendId, result.errorMessage);
            }
            wrappedPromise.set_value(std::move(result));
        } catch (const std::exception &e) {
            SCE_LOG_ERROR("EventDispatcherImpl: Exception executing scheduled event '{}' with sendId '{}': {}",
                          event.eventName, sendId, e.what());
            wrappedPromise.set_value(SendResult::error("Scheduled event execution failed: " + std::string(e.what()),
                                                       SendResult::ErrorType::INTERNAL_ERROR));
        }

        return wrappedPromise.get_future();

    } catch (const std::exception &e) {
        SCE_LOG_ERROR("EventDispatcherImpl: Error executing scheduled event '{}' with sendId '{}': {}", event.eventName,
                      sendId, e.what());

        std::promise<SendResult> errorPromise;
        errorPromise.set_value(SendResult::error("Failed to execute scheduled event: " + std::string(e.what()),
                                                 SendResult::ErrorType::INTERNAL_ERROR));
        return errorPromise.get_future();
    }
}

}  // namespace SCE
