// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#include "runtime/EventRaiserImpl.h"
#include "common/EventDataHelper.h"
#include "common/EventTypeHelper.h"
#include "common/IOProcessorHelper.h"
#include "common/LogToLogger.h"
#include "common/StringUtils.h"
#include "core/EventMatchingHelper.h"
#include "events/IEventDispatcher.h"
#include "events/PlatformEventRaiserHelper.h"
#include "runtime/StateSnapshot.h"
#include <algorithm>
#include <cstdint>
#include <mutex>
#include <vector>

namespace SCE {

// §scxml-5.10: Consolidated thread-local event context for callback execution
thread_local EventRaiserImpl::EventContext EventRaiserImpl::currentEventContext_;

EventRaiserImpl::EventRaiserImpl(EventCallback callback)
    : eventCallback_(std::move(callback)), scheduler_(nullptr), shutdownRequested_(false), isRunning_(false),
      immediateMode_(false) {
    SCE_LOG_DEBUG("EventRaiserImpl: Created with callback: {} (instance: {})", (eventCallback_ ? "set" : "none"),
                  (void *)this);

    // Zero Duplication Principle: Platform-specific initialization through Helper
    // Note: scheduler_ will be set later via setScheduler() for delayed event polling support
    platformHelper_ = createPlatformEventRaiserHelper(this, scheduler_);
    platformHelper_->start();

    SCE_LOG_DEBUG("EventRaiserImpl: Platform-specific initialization complete");
}

EventRaiserImpl::~EventRaiserImpl() {
    shutdown();
}

void EventRaiserImpl::setScheduler(std::shared_ptr<IEventScheduler> scheduler) {
    SCE_LOG_DEBUG("EventRaiserImpl: Setting EventScheduler for delayed event polling (WASM support)");
    scheduler_ = scheduler;

    // Recreate platform helper with scheduler support
    if (platformHelper_) {
        platformHelper_->shutdown();
    }

    // Reset shutdown flag so the new worker thread will run
    shutdownRequested_.store(false);

    platformHelper_ = createPlatformEventRaiserHelper(this, scheduler_);
    platformHelper_->start();

    SCE_LOG_DEBUG("EventRaiserImpl: EventScheduler set and platform helper reinitialized");
}

std::shared_ptr<IEventScheduler> EventRaiserImpl::getScheduler() const {
    return scheduler_;
}

size_t EventRaiserImpl::cancelEventsForSession(const std::string &senderSessionId) {
    if (senderSessionId.empty()) {
        SCE_LOG_WARN("EventRaiserImpl: Cannot cancel events for an empty sender session id");
        return 0;
    }

    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);

    // §scxml-6.4.3: Remove all queued events from the specified session
    // priority_queue doesn't support direct removal, so we need to rebuild it
    std::vector<QueuedEvent> remaining;
    size_t cancelledCount = 0;

    // Extract all events from the queue
    while (!synchronousQueue_.empty()) {
        QueuedEvent event = synchronousQueue_.top();
        synchronousQueue_.pop();

        // Check if this event was sent by the cancelled session. Both sides
        // are session ids: the SCXML processor sets the sender beside the
        // §scxml-C-1 location it writes as the origin (docs/adr/0090), and
        // the location is never read to find a session.
        if (event.sender == senderSessionId) {
            cancelledCount++;
            SCE_LOG_DEBUG("EventRaiserImpl: Cancelled queued event '{}' from session: {}", event.eventName,
                          senderSessionId);
        } else {
            // Keep events from other sessions
            remaining.push_back(event);
        }
    }

    // Rebuild the queue with remaining events
    for (const auto &event : remaining) {
        synchronousQueue_.push(event);
    }

    if (cancelledCount > 0) {
        SCE_LOG_INFO("EventRaiserImpl: Cancelled {} queued event(s) from session: {}", cancelledCount, senderSessionId);
    }

    return cancelledCount;
}

void EventRaiserImpl::shutdown() {
    if (!isRunning_.load()) {
        return;  // Already shut down
    }

    SCE_LOG_DEBUG("EventRaiserImpl: Shutting down async processing");

    // Signal shutdown
    shutdownRequested_.store(true);

    // Zero Duplication Principle: Platform-specific shutdown through Helper
    if (platformHelper_) {
        platformHelper_->shutdown();
    }

    // MEMORY LEAK FIX: Explicitly clear all internal data structures
    // This ensures no pending events leak
    {
        std::lock_guard<std::mutex> queueLock(queueMutex_);
        std::lock_guard<std::mutex> syncQueueLock(synchronousQueueMutex_);

        // Clear async event queue by creating empty queue and swapping
        std::queue<QueuedEvent> emptyQueue;
        eventQueue_.swap(emptyQueue);

        // Clear synchronous priority queue by creating empty queue and swapping
        std::priority_queue<QueuedEvent, std::vector<QueuedEvent>, QueuedEventComparator> emptySyncQueue;
        synchronousQueue_.swap(emptySyncQueue);
        heldDeliveries_.clear();
        turnReadingUs_.reset();
    }

    isRunning_.store(false);
    SCE_LOG_DEBUG("EventRaiserImpl: Shutdown complete");
}

void EventRaiserImpl::setEventCallback(EventCallback callback) {
    std::lock_guard<std::mutex> lock(callbackMutex_);
    bool hadCallback = (eventCallback_ != nullptr);
    eventCallback_ = std::move(callback);
    bool hasCallback = (eventCallback_ != nullptr);
    SCE_LOG_DEBUG(
        "EventRaiserImpl: Callback status changed - EventRaiser: {}, previous: {}, current: {}, immediateMode: {}",
        (void *)this, hadCallback ? "set" : "none", hasCallback ? "set" : "none", immediateMode_.load());
}

void EventRaiserImpl::clearEventCallback() {
    std::lock_guard<std::mutex> lock(callbackMutex_);
    eventCallback_ = nullptr;
    SCE_LOG_DEBUG("EventRaiserImpl: Event callback cleared");
}

void EventRaiserImpl::setForeignEntry(ForeignEntry entry) {
    auto installed = std::make_shared<const ForeignEntry>(std::move(entry));
    std::lock_guard<std::mutex> lock(callbackMutex_);
    foreignEntry_ = std::move(installed);
}

void EventRaiserImpl::clearForeignEntry() {
    std::lock_guard<std::mutex> lock(callbackMutex_);
    foreignEntry_.reset();
}

std::shared_ptr<const EventRaiserImpl::ForeignEntry> EventRaiserImpl::installedForeignEntry() const {
    std::lock_guard<std::mutex> lock(callbackMutex_);
    return foreignEntry_;
}

bool EventRaiserImpl::runByAnotherThread(const std::shared_ptr<const ForeignEntry> &entry) {
    return entry && entry->isForeignNow && entry->isForeignNow();
}

std::optional<bool> EventRaiserImpl::postFromAnotherThread(const Core::EventMetadata &raised, EventPriority priority) {
    const std::shared_ptr<const ForeignEntry> entry = installedForeignEntry();
    if (!entry || !entry->post || !runByAnotherThread(entry)) {
        return std::nullopt;
    }
    // The event as the machine's queue would have held it; its `_event.type` is
    // read off the queue it is taken from, as for any queued event.
    Core::EventMetadata event = raised;
    event.type.clear();
    const EventQueue queue = priority == EventPriority::INTERNAL ? EventQueue::Internal : EventQueue::External;
    SCE_LOG_DEBUG("EventRaiserImpl: '{}' raised from another thread while its machine runs; posted to its inbox",
                  event.name);
    return entry->post(std::move(event), queue);
}

void EventRaiserImpl::applyHeldBeforeExternalEnqueue() {
    const std::shared_ptr<const ForeignEntry> entry = installedForeignEntry();
    if (entry && entry->beforeExternalEnqueue) {
        entry->beforeExternalEnqueue();
    }
}

bool EventRaiserImpl::raiseEvent(const std::string &eventName, const std::string &eventData) {
    // Default to INTERNAL priority for backward compatibility (raise actions and #_internal targets)
    return raiseEventWithPriority(Core::EventMetadata(eventName, eventData), EventPriority::INTERNAL);
}

bool EventRaiserImpl::raiseInternalEvent(const std::string &eventName, const std::string &eventData) {
    // §scxml-3.13: Internal events have higher priority than external events
    // §scxml-4.2.2: enqueueing appends at the rear, so events raised by <raise> keep
    // their arrival order behind whatever is already queued.
    return raiseEventWithPriority(Core::EventMetadata(eventName, eventData), EventPriority::INTERNAL);
}

bool EventRaiserImpl::raiseExternalEvent(const std::string &eventName, const std::string &eventData) {
    // [EVENT ROUTING] Log when external event is raised (child receives event from parent)
    SCE_LOG_INFO("[EVENT ROUTING] EventRaiser receiving EXTERNAL event '{}' with data '{}'", eventName, eventData);

    // §scxml-5.10: External events have lower priority than internal events (test 510)
    return raiseEventWithPriority(Core::EventMetadata(eventName, eventData), EventPriority::EXTERNAL);
}

bool EventRaiserImpl::raiseExternalEvent(const Core::EventMetadata &event) {
    SCE_LOG_INFO("[EVENT ROUTING] EventRaiser receiving EXTERNAL event '{}' with origin '{}'", event.name,
                 Core::originAddressOf(event.origin));
    // §scxml-5.10: an event from outside the session, with the origin its
    // processor wrote (docs/adr/0090), on the external queue whatever it names.
    return raiseEventWithPriority(event, EventPriority::EXTERNAL);
}

bool EventRaiserImpl::raiseEvent(const std::string &eventName, const std::string &eventData, const std::string &sendId,
                                 bool) {
    // §scxml-5.10: Raise error event with sendid from failed send element
    Core::EventMetadata event(eventName, eventData);
    event.sendId = sendId;
    return raiseEventWithPriority(std::move(event), EventPriority::INTERNAL);
}

bool EventRaiserImpl::raiseEvent(const Core::EventMetadata &event) {
    // [EVENT ROUTING] Entry point logging - track calls from the session targets
    SCE_LOG_INFO("[EVENT ROUTING] EventRaiser::raiseEvent() ENTRY - event='{}', sender='{}', invokeId='{}', "
                 "origin='{}', EventRaiser instance={}",
                 event.name, event.sender, event.invokeId, Core::originAddressOf(event.origin), (void *)this);

    // §scxml-5.10: Raise event with full metadata (the origin pair, its sender and invoke ID)
    //
    // Queue membership answers one question only — which of the two queues
    // Appendix D's mainEventLoop drains this event from — and it is decided by
    // where the event came from, never by how it is named. An event another
    // session sent is external (§scxml-5.10.1, W3C Test 252: child->parent),
    // and the SCXML processor says so by naming its sender; the origin's
    // address is never read to decide it. Everything the processor raises for itself is internal:
    // §scxml-3.12.2 signals an error with an `error.*` event placed on the
    // queue and processed like any other — never delivered inline, and simply
    // dropped when no transition matches it — and 3.7 puts `done.state.<id>`
    // there too. `done.invoke.<id>` is external and stays so without a name
    // test, because 6.4.2 has it returned by the invoked service —
    // `InvokeExecutor` raises it with the child's session id as its sender,
    // which is exactly the branch below.
    //
    // Naming the done/error families here once forced them external for an
    // unrelated reason: to stop them being delivered inline (W3C Test 230 —
    // a child completing mid-transition must not re-enter the parent). That
    // is a re-entrancy property, not a queue, and it has its own guard in
    // `raiseEventWithPriority` below, where `isPlatformEvent` gates immediate
    // mode directly. Conflating the two put `error.*` and `done.state.*` on
    // the external queue, where the autoforward step hands whatever it
    // dequeues to every `autoforward` child — events the spec never forwards,
    // reaching children that must not see them.
    EventPriority priority = EventPriority::INTERNAL;
    if (!event.sender.empty()) {
        // §scxml-5.10.1: Events from other SCXML sessions are EXTERNAL
        // This ensures correct event priority ordering (FIFO within same priority)
        priority = EventPriority::EXTERNAL;
    }

    SCE_LOG_INFO("[EVENT ROUTING] EventRaiser::raiseEvent() calling raiseEventWithPriority() - priority={}",
                 (priority == EventPriority::INTERNAL ? "INTERNAL" : "EXTERNAL"));

    return raiseEventWithPriority(event, priority);
}

bool EventRaiserImpl::raiseEventWithPriority(Core::EventMetadata event, EventPriority priority, int64_t timestampNs) {
    const std::string &eventName = event.name;
    const std::string &eventData = event.data;
    // §scxml-B-2: Parse JSON eventData to ScriptValue at pipeline level (engine-agnostic)
    // Covers all entry points: EventTargets, HTTP callbacks, AOT, DoneData
    if (!event.typedData.has_value() && !eventData.empty()) {
        event.typedData = EventDataHelper::jsonStringToScriptValue(eventData);
    }

    // §scxml-C-1 requires `_event.origin` to be the SENDER's published
    // `_ioprocessors` location. The event carries that location as the pair
    // the delivering processor wrote when it built the event, and the sender's
    // session id beside it (docs/adr/0090): `_event.origin` reads the pair,
    // while `getFinalizeScriptForChildSession` and
    // `shouldFilterCancelledInvokeEvent` look sessions up by the sender, the id
    // they were registered under. One value for each reader, so nothing here
    // converts one spelling into the other (W3C 233/234).

    SCE_LOG_INFO("[EVENT ROUTING] EventRaiser::raiseEventWithPriority() ENTRY - event='{}', priority={}, isRunning={}, "
                 "immediateMode={}, EventRaiser instance={}",
                 eventName, (priority == EventPriority::INTERNAL ? "INTERNAL" : "EXTERNAL"), isRunning_.load(),
                 immediateMode_.load(), (void *)this);

    SCE_LOG_DEBUG("EventRaiserImpl::raiseEventWithPriority called - event: '{}', data: '{}', priority: {}, EventRaiser "
                  "instance: {}",
                  eventName, eventData, (priority == EventPriority::INTERNAL ? "INTERNAL" : "EXTERNAL"), (void *)this);

    if (!isRunning_.load()) {
        SCE_LOG_ERROR("[EVENT ROUTING] FAILED: EventRaiser is NOT RUNNING - cannot raise event '{}'", eventName);
        SCE_LOG_WARN("EventRaiserImpl: Cannot raise event '{}' - processor is shut down", eventName);
        return false;
    }

    // §scxml-3.12.2: the processor raises `error.*` events, and the clause
    // bounds what happens to one nothing matches. It says nothing about one a
    // handler DOES match and answers with the same failure — the failure
    // raises the error, the same transition answers it, and this raiser is
    // dispatched into again from inside its own dispatch, forever. Measured
    // 2026-08-19: `processEvent` never came back. So the chain is cut here,
    // and `getErrorCascadeEvents()` is how the host learns it was.
    //
    // Only the engine's own error events are refused: an author's `<raise>`
    // inside an error handler is the document doing its job.
    if (handlingErrorEvent_.load() && SCE::Core::EventMatchingHelper::isErrorEvent(eventName)) {
        if (errorCascadeDepth_.fetch_add(1) + 1 >= MAX_ERROR_CASCADE_DEPTH) {
            const uint32_t refused = errorCascadeEvents_.fetch_add(1) + 1;
            {
                std::lock_guard<std::mutex> lock(lastErrorCascadeEventMutex_);
                lastErrorCascadeEvent_ = eventName;
            }
            if (refused == 1) {
                SCE_LOG_ERROR("EventRaiserImpl: an error handler has raised an error {} times over; refusing to "
                              "feed the chain - the document's error handling is failing",
                              MAX_ERROR_CASCADE_DEPTH);
            }
            // Fire-and-forget, exactly as a queued raise reports: the caller
            // asked for an event to be delivered and this raiser owns whether
            // it is, which is the same contract every other refusal here has.
            return true;
        }
    }

    SCE_LOG_INFO("[EVENT ROUTING] EventRaiser IS RUNNING - proceeding with event routing");

    // W3C SCXML compliance: Check if immediate mode is enabled
    // W3C SCXML Test 230: Platform events (done.*, error.*) must ALWAYS be queued
    // to prevent nested processing issues when child completes during parent transition
    // Whether a session is stepped is a property of that session's raiser, not of the scheduler
    // it shares: the host that steps a session (the interactive runner starts it with
    // `start(false)`) keeps immediate mode off for it. The scheduler's mode is the clock's, and
    // a child session shares its parent's scheduler, so reading the mode here would queue the
    // events of a child nobody steps and leave them there.
    // §scxml-3.13: EXTERNAL events must NOT bypass INTERNAL events in the queue
    // EXTERNAL events can use immediate mode only if no INTERNAL events are queued (Test 422)
    bool isPlatform = isPlatformEvent(eventName);
    bool isInternal = (priority == EventPriority::INTERNAL);
    bool hasInternalEvents = hasQueuedInternalEvents();

    if (immediateMode_.load() && !isPlatform) {
        // §scxml-3.13: INTERNAL events always use immediate mode
        //
        // §scxml-D-mainEventLoop: an EXTERNAL event may skip the queue only
        // when there is nothing it would jump ahead of. Testing the INTERNAL
        // queue alone is not that condition — an EXTERNAL event already queued
        // is equally entitled to be processed first, and letting a later
        // arrival overtake it breaks the run-to-completion order the loop
        // exists to impose. That is observable from a second session: a child
        // started by `<invoke>` sends to `#_parent` while an event the parent
        // queued for itself on the way in is still waiting, and the parent
        // ends up acting on the child's report before it has forwarded the
        // event the child was supposed to see.
        bool canProcessImmediately = isInternal || !hasQueuedEvents();

        if (canProcessImmediately) {
            // Immediate processing allowed
            size_t queueSize = 0;
            {
                std::lock_guard<std::mutex> lock(synchronousQueueMutex_);
                queueSize = synchronousQueue_.size();
            }
            SCE_LOG_DEBUG("EventRaiserImpl: Processing {} event '{}' immediately (SCXML mode, hasInternalEvents={}, "
                          "queueSize={})",
                          (isInternal ? "INTERNAL" : "EXTERNAL"), eventName, hasInternalEvents, queueSize);

            // Get callback under lock
            EventCallback callback;
            {
                std::lock_guard<std::mutex> lock(callbackMutex_);
                callback = eventCallback_;
            }

            if (callback) {
                try {
                    // §scxml-5.10: RAII guard sets all event context fields and clears on scope exit
                    EventContext ctx;
                    ctx.origin = event.origin;
                    ctx.sender = event.sender;
                    ctx.sendId = event.sendId;
                    ctx.invokeId = event.invokeId;
                    ctx.eventType = EventTypeHelper::classifyEventType(eventName, !isInternal);
                    ctx.typedData = event.typedData;
                    ctx.isExternalQueue = !isInternal;
                    EventContextGuard guard(ctx);

                    // The same chain bookkeeping the queued path does below:
                    // an error raised while this dispatch runs was raised by
                    // the handler answering an error. Saved and restored
                    // rather than cleared — executable content dispatches into
                    // this raiser again, so these calls nest.
                    ErrorChainScope chain(*this, eventName);
                    bool result = callback(eventName, eventData);
                    return result;
                } catch (const std::exception &e) {
                    SCE_LOG_ERROR("EventRaiserImpl: Exception in immediate processing: {}", e.what());
                    return false;
                }
            } else {
                SCE_LOG_WARN(
                    "EventRaiserImpl: No callback set for immediate event: {} - EventRaiser: {}, immediateMode: {}",
                    eventName, (void *)this, immediateMode_.load());
                return false;
            }
        }  // end if (canProcessImmediately)
    }  // end if (immediateMode_.load() && !isPlatform)

    // docs/adr/0084, D8: the queues are the owner's, the thread running the
    // machine's macrostep. A raise made on another thread while one runs is posted
    // to the machine's inbox and applied at the macrostep's boundary, rather than
    // put on a queue the running macrostep is reading.
    if (const std::optional<bool> posted = postFromAnotherThread(event, priority)) {
        return *posted;
    }

    // docs/adr/0084, D2: the external queue takes events in the order they
    // arrived. A post another thread made before this raise (an HTTP listener's
    // delivery the raising thread waited on, W3C test 201) has arrived first, so
    // the machine applies what its inbox holds before this event joins the queue,
    // and not only at the macrostep's boundary. Done before the queue's lock is
    // taken, since applying a post puts it on this same queue. An internal raise
    // (`<raise>`, a platform error) does not wait for posts: the internal queue is
    // the running macrostep's own, and arrival order is the external queue's.
    if (priority == EventPriority::EXTERNAL) {
        applyHeldBeforeExternalEnqueue();
    }

    // SCXML compliance: Use synchronous queue when immediate mode is disabled
    // §scxml-3.13: EXTERNAL events queued when INTERNAL events are pending
    {
        std::lock_guard<std::mutex> lock(synchronousQueueMutex_);

        // Restore original timestamp for snapshot restoration (FIFO order preservation)
        std::chrono::steady_clock::time_point timestamp;
        if (timestampNs > 0) {
            // Restore from snapshot: use original timestamp
            timestamp = std::chrono::steady_clock::time_point(std::chrono::nanoseconds(timestampNs));
        } else {
            // New event: use current time
            timestamp = std::chrono::steady_clock::time_point();  // Will be set to now() in constructor
        }

        synchronousQueue_.emplace(eventName, eventData, priority, event.origin, event.sender, event.sendId,
                                  event.invokeId, timestamp, event.typedData);

        // Enhanced logging: explain why event was queued instead of processed immediately
        std::string reason = "immediateMode disabled";
        if (immediateMode_.load()) {
            if (isPlatform) {
                reason = "platform event (done.*/error.*)";
            } else if (!isInternal && hasInternalEvents) {
                reason = "EXTERNAL event blocked by INTERNAL events (W3C 5.9.2)";
            }
        }

        SCE_LOG_DEBUG("EventRaiserImpl: Event '{}' queued with priority {} (reason: {}) - queue size now: {}",
                      eventName, (priority == EventPriority::INTERNAL ? "INTERNAL" : "EXTERNAL"), reason,
                      synchronousQueue_.size());
        SCE_LOG_DEBUG(
            "EventRaiserImpl: Event '{}' queued for synchronous processing (SCXML compliance) with {} priority",
            eventName, (priority == EventPriority::INTERNAL ? "INTERNAL" : "EXTERNAL"));
        SCE_LOG_DEBUG("EventRaiserImpl: Synchronous queue size after queueing: {}", synchronousQueue_.size());
    }

    // SCXML "fire and forget" - always return true for queuing
    return true;
}

EventRaiserImpl::ErrorChainScope::ErrorChainScope(EventRaiserImpl &raiser, const std::string &eventName)
    : raiser_(raiser) {
    const bool isError = SCE::Core::EventMatchingHelper::isErrorEvent(eventName);
    // Dispatching anything else does NOT end the chain. An earlier draft reset
    // the depth here on every non-error event, which reads as the careful
    // choice and is the opposite: a handler that raises its own event before
    // failing — a document that logs, then fails, which is most of them —
    // leaves the queue alternating `tick, error, tick, error…`, and each
    // `tick` put the ceiling back out of reach. The count needs no such guard,
    // because it only ever rises while an error handler is running.
    raiser_.dispatchDepth_.fetch_add(1);
    previous_ = raiser_.handlingErrorEvent_.exchange(isError);
}

EventRaiserImpl::ErrorChainScope::~ErrorChainScope() {
    raiser_.handlingErrorEvent_.store(previous_);
    raiser_.dispatchDepth_.fetch_sub(1);
}

void EventRaiserImpl::resetErrorCascadeDepth() {
    // §scxml-3.12.2: the host has called in again, so the chain the last call
    // built is over. Only the depth — `errorCascadeEvents_` is what the host
    // reads and is a fact about the past.
    errorCascadeDepth_.store(0);
}

uint32_t EventRaiserImpl::getErrorCascadeEvents() const {
    // §scxml-3.12.2: the clause covers the error nobody answers; this counts
    // the error answered by a handler that fails the same way every time,
    // which the clause does not reach and which this raiser had to end.
    return errorCascadeEvents_.load();
}

std::string EventRaiserImpl::getLastErrorCascadeEvent() const {
    std::lock_guard<std::mutex> lock(lastErrorCascadeEventMutex_);
    return lastErrorCascadeEvent_;
}

bool EventRaiserImpl::isReady() const {
    std::lock_guard<std::mutex> lock(callbackMutex_);
    return eventCallback_ != nullptr && isRunning_.load();
}

void EventRaiserImpl::eventProcessingWorker() {
    SCE_LOG_DEBUG("EventRaiserImpl: Worker thread started");

    while (platformHelper_->shouldProcessEvents()) {
        // Zero Duplication Principle: Platform-specific wait logic through Helper
        platformHelper_->waitForEvents();

        std::unique_lock<std::mutex> lock(queueMutex_);

        // Process all queued events
        while (!eventQueue_.empty() && platformHelper_->shouldProcessEvents()) {
            QueuedEvent event = eventQueue_.front();
            eventQueue_.pop();

            // Release lock during event processing to prevent deadlock
            lock.unlock();

            // Process the event
            processEvent(event);

            // Reacquire lock for next iteration
            lock.lock();
        }
    }

    SCE_LOG_DEBUG("EventRaiserImpl: Worker thread stopped");
}

void EventRaiserImpl::processEvent(const QueuedEvent &event) {
    // Get callback under lock
    EventCallback callback;
    {
        std::lock_guard<std::mutex> lock(callbackMutex_);
        callback = eventCallback_;
    }

    if (!callback) {
        SCE_LOG_WARN("EventRaiserImpl: No callback set for event: {}", event.eventName);
        return;
    }

    try {
        SCE_LOG_DEBUG("EventRaiserImpl: Processing event '{}' with data: {}", event.eventName, event.eventData);

        // §scxml-5.10: RAII guard sets all event context fields and clears on scope exit
        bool isExternal = (event.priority == EventPriority::EXTERNAL);
        EventContext ctx;
        ctx.origin = event.origin;
        ctx.sender = event.sender;
        ctx.sendId = event.sendId;
        ctx.invokeId = event.invokeId;
        ctx.eventType = EventTypeHelper::classifyEventType(event.eventName, isExternal);
        ctx.typedData = event.typedData;
        ctx.isExternalQueue = isExternal;
        EventContextGuard guard(ctx);

        bool result = callback(event.eventName, event.eventData);
        SCE_LOG_DEBUG("EventRaiserImpl: Event '{}' processed with result: {}", event.eventName, result);

    } catch (const std::exception &e) {
        SCE_LOG_ERROR("EventRaiserImpl: Exception while processing event '{}': {}", event.eventName, e.what());
    }
}

void EventRaiserImpl::setImmediateMode(bool immediate) {
    immediateMode_.store(immediate);
    SCE_LOG_DEBUG("EventRaiserImpl: Immediate mode {}", immediate ? "enabled" : "disabled");
}

void EventRaiserImpl::processQueuedEvents() {
    // Hot path: fires per microstep with ~empty queue on most calls (2k+ hits
    // per W3C harness run). Trace-only so Debug-level logs stay focused on
    // state-machine events, not event-loop plumbing.
    SCE_LOG_TRACE("EventRaiserImpl: Processing all queued events synchronously");

    // §scxml-6.2: Poll EventScheduler for ready delayed events (platform-transparent)
    // Platform-specific behavior: WASM polls, Native no-op (background thread handles it)
    if (platformHelper_) {
        platformHelper_->pollScheduler();
    }

    // Process all currently queued synchronous events with W3C SCXML priority ordering
    std::vector<QueuedEvent> eventsToProcess;
    const std::shared_ptr<const ForeignEntry> entry = installedForeignEntry();

    // Move all synchronous queued events to local vector under lock
    {
        std::lock_guard<std::mutex> lock(synchronousQueueMutex_);

        // docs/adr/0084, D8: while another thread runs the machine, the queues are
        // that thread's, and its main event loop takes what they hold. A drain made
        // here then would take an internal event off the queue the running
        // macrostep reads and hand it back through the inbox, which applies it only
        // at a later boundary: an `error.communication` a `<send>` raised was
        // taken after the external event the same `<onentry>` sent next, once the
        // machine had left the state that answers it. Asked under the queue's lock,
        // so a thread that claims the machine after the answer queues nothing until
        // this drain has taken what was there before.
        if (runByAnotherThread(entry)) {
            SCE_LOG_TRACE("EventRaiserImpl: another thread runs the machine; its loop takes the queued events");
            return;
        }
        SCE_LOG_TRACE("EventRaiserImpl: Synchronous queue size before processing: {}", synchronousQueue_.size());

        // W3C SCXML compliance: priority_queue already maintains priority order
        // Extract all events in priority order
        while (!synchronousQueue_.empty()) {
            eventsToProcess.push_back(synchronousQueue_.top());
            synchronousQueue_.pop();
        }

        SCE_LOG_TRACE("EventRaiserImpl: Events extracted in priority order for processing: {}", eventsToProcess.size());
    }

    // Events are already in correct priority order from priority_queue
    SCE_LOG_TRACE("EventRaiserImpl: Events already sorted by W3C SCXML priority (INTERNAL first, then EXTERNAL)");

    // [W3C193 DEBUG] Log the event processing order
    for (size_t i = 0; i < eventsToProcess.size(); ++i) {
        const auto &event = eventsToProcess[i];
        SCE_LOG_DEBUG("EventRaiserImpl: [W3C193 DEBUG] Event processing order[{}]: '{}' with priority {}", i,
                      event.eventName, (event.priority == EventPriority::INTERNAL ? "INTERNAL" : "EXTERNAL"));
    }

    // Process events without holding the queue lock
    for (size_t i = 0; i < eventsToProcess.size(); ++i) {
        const auto &event = eventsToProcess[i];
        SCE_LOG_DEBUG("EventRaiserImpl: Synchronously processing queued event '{}' with {} priority", event.eventName,
                      (event.priority == EventPriority::INTERNAL ? "INTERNAL" : "EXTERNAL"));

        // Use common callback execution method. A state machine takes each
        // delivery as a macrostep of its own, bounded by its own main event
        // loop; there is no budget of the machine's for this drain to spend.
        executeEventCallback(event);
    }

    SCE_LOG_TRACE("EventRaiserImpl: Finished processing all queued events");
}

bool EventRaiserImpl::processNextQueuedEvent() {
    SCE_LOG_DEBUG("EventRaiserImpl: Processing ONE queued event (W3C SCXML compliance)");

    // §scxml-D-mainEventLoop: dequeue, *then* dispatch. The algorithm removes
    // the event before it runs `applyFinalize` and selects transitions, and
    // §scxml-6.5.2's "right before it removes the event from the event queue
    // for processing" is still honoured because `<finalize>` runs inside the
    // callback below, ahead of transition selection — so the ordering holds
    // without leaving the event in the queue across the dispatch.
    //
    // Leaving it there is not a smaller change, it is a different algorithm.
    // Executable content dispatched from a transition re-enters this drain
    // (`<send>` -> dispatcher -> processQueuedEvents), and a re-entrant call
    // sees the event still at the head and processes it a second time.
    // Removal afterwards then compared `top().eventName` against the name it
    // started with, which is not identity: once the nested pass had changed
    // the head, the compare failed and the event was never removed at all.
    // One `<send>` inside a targetless transition was enough to reprocess a
    // single event hundreds of times while the event it raised never ran.
    QueuedEvent eventToProcess{"", "", EventPriority::EXTERNAL};
    const std::shared_ptr<const ForeignEntry> entry = installedForeignEntry();

    {
        std::lock_guard<std::mutex> lock(synchronousQueueMutex_);

        // docs/adr/0084, D8: the queues of a machine another thread runs are that
        // thread's (`processQueuedEvents`), so this step takes nothing.
        if (runByAnotherThread(entry)) {
            SCE_LOG_DEBUG("EventRaiserImpl: another thread runs the machine; it takes the queued events");
            return false;
        }

        if (synchronousQueue_.empty()) {
            SCE_LOG_DEBUG("EventRaiserImpl: No queued events to process");
            return false;
        }

        // W3C SCXML compliance: Get highest priority event (INTERNAL before EXTERNAL)
        eventToProcess = synchronousQueue_.top();
        synchronousQueue_.pop();
        SCE_LOG_DEBUG(
            "EventRaiserImpl: Dequeued event '{}' with priority {} - {} events left in queue", eventToProcess.eventName,
            (eventToProcess.priority == EventPriority::INTERNAL ? "INTERNAL" : "EXTERNAL"), synchronousQueue_.size());
    }

    // Dispatch happens with the queue lock RELEASED.
    //
    // The callback runs the state machine, and a transition it selects can
    // reach straight back into this object: exiting a state cancels that
    // state's `<invoke>`, and cancelling an invoke calls
    // `cancelEventsForSession`, which takes this same mutex. `std::mutex` is
    // not recursive, so dispatching while holding it deadlocked the calling
    // thread against itself — every thread parked in `futex_wait`, no
    // progress, no diagnostic. Measured on
    // `DonedataLocalInvokeTest.ParentObservesDonedataOnDoneInvoke`, whose
    // `done.invoke.inv_param` arrives as an EXTERNAL event and whose
    // transition exits the state that owns the invoke.
    executeEventCallback(eventToProcess);

    // The answer is that an event was taken, which is what IEventRaiser
    // promises. The callback answers a different question — whether a
    // transition was selected — and a step whose event no active state
    // answered is still a step: the event is off the queue and discarded
    // (§scxml-3.1.2). Returning the callback's answer made that step read as
    // an empty queue, so a host stepping one event at a time lost both the
    // step and the event. Measured 2026-09-25 on W3C test 240 in the
    // interactive runner: an ended child's done.invoke, which outlives the
    // parent leaving the invoking state (W3C test 236), reached a state that
    // does not answer it, and the forward run stopped short of `pass`.
    return true;
}

bool EventRaiserImpl::executeEventCallback(const QueuedEvent &event) {
    // Get callback under lock
    EventCallback callback;
    {
        std::lock_guard<std::mutex> lock(callbackMutex_);
        callback = eventCallback_;
    }

    if (!callback) {
        SCE_LOG_WARN("EventRaiserImpl: No callback set for event: {}", event.eventName);
        return false;
    }

    try {
        SCE_LOG_DEBUG("EventRaiserImpl: Processing event '{}' with data '{}' from sender '{}'", event.eventName,
                      event.eventData, event.sender);

        // §scxml-5.10: RAII guard sets all event context fields and clears on scope exit
        bool isExternal = (event.priority == EventPriority::EXTERNAL);
        EventContext ctx;
        ctx.origin = event.origin;
        ctx.sender = event.sender;
        ctx.sendId = event.sendId;
        ctx.invokeId = event.invokeId;
        ctx.eventType = EventTypeHelper::classifyEventType(event.eventName, isExternal);
        ctx.typedData = event.typedData;
        ctx.isExternalQueue = isExternal;
        EventContextGuard guard(ctx);

        // Store last processed event for time-travel debugging
        {
            std::lock_guard<std::mutex> lock(lastProcessedEventMutex_);
            lastProcessedEventName_ = event.eventName;
            lastProcessedEventData_ = event.eventData;
        }

        // An error raised from here on is raised *by an error handler*, which
        // is the one situation this raiser cannot leave to the document: the
        // handler that failed is the same one that will answer the failure.
        // The scope is what `raiseEventWithPriority` reads to tell that apart
        // from a first failure, and it restores rather than clears because a
        // transition's executable content dispatches through here again.
        ErrorChainScope chain(*this, event.eventName);
        bool result = callback(event.eventName, event.eventData);
        SCE_LOG_DEBUG("EventRaiserImpl: Event '{}' processed with result: {}", event.eventName, result);
        return result;  // Return actual callback result (transition success/failure)
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("EventRaiserImpl: Exception processing event '{}': {}", event.eventName, e.what());
        return false;
    }
}

bool EventRaiserImpl::hasQueuedEvents() const {
    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);
    return !synchronousQueue_.empty();
}

bool EventRaiserImpl::hasQueuedInternalEvents() const {
    // §scxml-3.13: Check if INTERNAL priority events are in the queue
    // This is used to enforce event priority - EXTERNAL events should not bypass
    // INTERNAL events that are already queued
    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);

    // Performance optimization: QueuedEventComparator ensures INTERNAL (priority 0)
    // events are always at the top of the queue before EXTERNAL (priority 1) events.
    // Therefore, we only need to check the top element instead of copying entire queue.
    // O(1) time complexity vs O(n) for full queue copy.
    if (synchronousQueue_.empty()) {
        return false;
    }

    return synchronousQueue_.top().priority == EventPriority::INTERNAL;
}

template <typename Visit> auto EventRaiserImpl::overTheHeadOf(EventQueue queue, Visit &&visit) {
    const EventPriority wanted = queue == EventQueue::Internal ? EventPriority::INTERNAL : EventPriority::EXTERNAL;
    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);

    // QueuedEventComparator keeps every INTERNAL event ahead of every
    // EXTERNAL one, so the internal queue's head is the structure's head, and
    // the external queue's head is the first event under whatever internal
    // events are queued above it. Those are set aside and put back; each
    // keeps its timestamp and sequence, so none of them moves.
    std::vector<QueuedEvent> setAside;
    if (wanted == EventPriority::EXTERNAL) {
        while (!synchronousQueue_.empty() && synchronousQueue_.top().priority == EventPriority::INTERNAL) {
            setAside.push_back(synchronousQueue_.top());
            synchronousQueue_.pop();
        }
    }

    const bool hasHead = !synchronousQueue_.empty() && synchronousQueue_.top().priority == wanted;
    auto result = visit(synchronousQueue_, hasHead, wanted == EventPriority::EXTERNAL);

    for (auto &event : setAside) {
        synchronousQueue_.push(std::move(event));
    }
    return result;
}

std::optional<Core::EventMetadata> EventRaiserImpl::takeQueuedEvent(EventQueue queue) {
    return overTheHeadOf(queue, [](auto &synchronousQueue, bool hasHead, bool isExternal) {
        std::optional<Core::EventMetadata> taken;
        if (hasHead) {
            const QueuedEvent &head = synchronousQueue.top();
            taken = Core::EventMetadata(head.eventName, head.eventData,
                                        EventTypeHelper::classifyEventType(head.eventName, isExternal), head.sendId,
                                        head.invokeId, head.origin, head.sender);
            taken->typedData = head.typedData;
            // No `lastProcessedEvent` record, unlike a dispatch. Taking is not
            // processing — a machine that has reached its final state empties its
            // queues through here — and the interactive runner reads that record
            // right after the step it drove, to learn which event the step was.
            synchronousQueue.pop();
        }
        return taken;
    });
}

std::optional<std::string> EventRaiserImpl::peekQueuedEventName(EventQueue queue) {
    // Nothing the peek touched is observable afterwards: the head stays where it
    // is, and the events set aside above it go back with the timestamp and
    // sequence they were queued under.
    return overTheHeadOf(queue, [](auto &synchronousQueue, bool hasHead, bool) {
        std::optional<std::string> name;
        if (hasHead) {
            name = synchronousQueue.top().eventName;
        }
        return name;
    });
}

bool EventRaiserImpl::enqueue(const Core::EventMetadata &event, EventQueue queue) {
    if (!isRunning_.load()) {
        SCE_LOG_WARN("EventRaiserImpl: Cannot queue event '{}' - processor is shut down", event.name);
        return false;
    }
    // Straight onto the queue, past everything `raiseEventWithPriority`
    // decides: the event is already in a state machine's hands, so there is
    // no immediate dispatch to consider, and the error-cascade ceiling was
    // either applied when the event was raised or never applied to it at all
    // — a host handing an event over is not an error handler failing again.
    const EventPriority priority = queue == EventQueue::Internal ? EventPriority::INTERNAL : EventPriority::EXTERNAL;
    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);
    synchronousQueue_.emplace(event.name, event.data, priority, event.origin, event.sender, event.sendId,
                              event.invokeId, std::chrono::steady_clock::time_point(), event.typedData);
    return true;
}

bool EventRaiserImpl::dispatchTaken(const std::string &eventName, const std::function<bool()> &dispatch) {
    ErrorChainScope chain(*this, eventName);
    return dispatch();
}

void EventRaiserImpl::getEventQueues(std::vector<EventSnapshot> &outInternal,
                                     std::vector<EventSnapshot> &outExternal) const {
    outInternal.clear();
    outExternal.clear();

    // §scxml-3.13: Internal queue has higher priority than external queue
    // Copy synchronousQueue_ and separate by priority
    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);

    // Priority queue doesn't support iteration, so copy to vector first
    auto queueCopy = synchronousQueue_;
    std::vector<QueuedEvent> allEvents;

    while (!queueCopy.empty()) {
        allEvents.push_back(queueCopy.top());
        queueCopy.pop();
    }

    // Separate by priority (INTERNAL vs EXTERNAL)
    // §scxml-5.10.1: Capture complete event metadata for _event object restoration
    // Preserve timestamps for FIFO ordering during snapshot restore
    for (const auto &event : allEvents) {
        // Convert timestamp to nanoseconds since epoch for serialization
        int64_t timestampNs =
            std::chrono::duration_cast<std::chrono::nanoseconds>(event.timestamp.time_since_epoch()).count();

        // The snapshot's origin field holds the sender's session id where a
        // session sent the event, and the origin's address otherwise.
        EventSnapshot snapshot(event.eventName, event.eventData, event.sendId, Core::originProcessorOf(event.origin),
                               event.sender.empty() ? Core::originAddressOf(event.origin) : event.sender,
                               event.invokeId, timestampNs);

        if (event.priority == EventPriority::INTERNAL) {
            outInternal.push_back(snapshot);
        } else {
            outExternal.push_back(snapshot);
        }
    }

    // docs/adr/0172, D3: what is held for a later turn will arrive, so it is shown,
    // marked held and with the moment it came due, after what is queued, in the queue
    // of this session it joins (a send to another session is shown as external, with
    // its target).
    for (const auto &held : heldDeliveries_) {
        EventSnapshot snapshot(held.name, held.data, held.sendId, "", "", "", 0);
        snapshot.held = true;
        snapshot.dueAtUs = held.dueAt.count();
        snapshot.heldTarget = held.target;
        if (held.target == "#_internal") {
            outInternal.push_back(snapshot);
        } else {
            outExternal.push_back(snapshot);
        }
    }

    SCE_LOG_DEBUG("EventRaiserImpl: Queue snapshot retrieved - internal: {}, external: {}", outInternal.size(),
                  outExternal.size());
}

void EventRaiserImpl::clearQueue() {
    // W3C SCXML: Clear all queued events for time-travel debugging
    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);

    // Count events before clearing for logging
    auto queueCopy = synchronousQueue_;
    size_t clearedCount = 0;
    while (!queueCopy.empty()) {
        clearedCount++;
        queueCopy.pop();
    }

    // Clear the queue by swapping with empty priority_queue
    std::priority_queue<QueuedEvent, std::vector<QueuedEvent>, QueuedEventComparator> emptyQueue;
    synchronousQueue_.swap(emptyQueue);
    heldDeliveries_.clear();

    SCE_LOG_DEBUG("EventRaiserImpl: Cleared {} queued events for state restoration", clearedCount);
}

bool EventRaiserImpl::holdUntilItsTurn(HeldDelivery held) {
    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);
    if (!turnReadingUs_ || held.dueAt.count() <= *turnReadingUs_) {
        return false;
    }
    SCE_LOG_DEBUG("EventRaiserImpl: '{}' came due at {}us, after the reading {}us of the turn running now; held for "
                  "the next turn",
                  held.name, held.dueAt.count(), *turnReadingUs_);
    heldDeliveries_.push_back(std::move(held));
    return true;
}

std::vector<std::function<void()>> EventRaiserImpl::openTurnAt(std::optional<int64_t> readingUs) {
    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);
    turnReadingUs_ = readingUs;
    std::vector<std::function<void()>> due;
    if (!readingUs || heldDeliveries_.empty()) {
        return due;
    }
    // In the order the deliveries came due: released in that order, so a stable sort
    // keeps the order of two due at one moment, as a generated engine's turn pops
    // them earliest deadline first.
    std::stable_sort(heldDeliveries_.begin(), heldDeliveries_.end(),
                     [](const HeldDelivery &a, const HeldDelivery &b) { return a.dueAt < b.dueAt; });
    std::vector<HeldDelivery> later;
    for (auto &held : heldDeliveries_) {
        if (held.dueAt.count() > *readingUs) {
            later.push_back(std::move(held));
        } else {
            due.push_back(std::move(held.deliver));
        }
    }
    heldDeliveries_ = std::move(later);
    return due;
}

void EventRaiserImpl::closeTurn() {
    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);
    turnReadingUs_.reset();
}

bool EventRaiserImpl::holdsReleasesDueBy(int64_t nowUs) const {
    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);
    return std::any_of(heldDeliveries_.begin(), heldDeliveries_.end(),
                       [nowUs](const HeldDelivery &held) { return held.dueAt.count() <= nowUs; });
}

bool EventRaiserImpl::cancelHeld(const std::string &sendId) {
    if (sendId.empty()) {
        return false;
    }
    std::lock_guard<std::mutex> lock(synchronousQueueMutex_);
    const auto held = std::find_if(heldDeliveries_.begin(), heldDeliveries_.end(),
                                   [&sendId](const HeldDelivery &entry) { return entry.sendId == sendId; });
    if (held == heldDeliveries_.end()) {
        return false;
    }
    heldDeliveries_.erase(held);
    return true;
}

bool EventRaiserImpl::getLastProcessedEvent(std::string &outEventName, std::string &outEventData) const {
    // Retrieve last processed event for time-travel debugging
    std::lock_guard<std::mutex> lock(lastProcessedEventMutex_);

    if (lastProcessedEventName_.empty()) {
        return false;
    }

    outEventName = lastProcessedEventName_;
    outEventData = lastProcessedEventData_;
    return true;
}

}  // namespace SCE