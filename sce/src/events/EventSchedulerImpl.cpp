// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#include "events/EventSchedulerImpl.h"
#include "common/LogToLogger.h"
#include "common/UniqueIdGenerator.h"
#include <algorithm>
#include <chrono>
#include <cstdint>
#include <iomanip>
#include <sstream>

namespace SCE {

EventSchedulerImpl::EventSchedulerImpl(EventExecutionCallback executionCallback)
    : executionCallback_(std::move(executionCallback)) {
    if (!executionCallback_) {
        throw std::invalid_argument("EventSchedulerImpl requires a valid execution callback");
    }

    running_ = true;

#if !SCE_HAS_THREADS
    SCE_LOG_DEBUG("EventSchedulerImpl: Scheduler started host-driven (no threads in this build)");
#else
    SCE_LOG_DEBUG("EventSchedulerImpl: Scheduler started with timer thread and {} callback threads",
                  CALLBACK_THREAD_POOL_SIZE);
#endif
}

EventSchedulerImpl::~EventSchedulerImpl() {
    requestThreadsStop();

#if SCE_HAS_THREADS
    callbackCondition_.notify_all();
    timerCondition_.notify_all();

    for (auto &thread : callbackThreads_) {
        if (thread.joinable()) {
            thread.join();
        }
    }

    if (timerThread_.joinable()) {
        timerThread_.join();
    }
#endif

    {
        std::unique_lock<std::shared_mutex> lock(mutex_);

        // Clear std::map (simpler than priority_queue)
        executionQueue_.clear();
        sendIdIndex_.clear();
        sessionQueues_.clear();
        sessionExecuting_.clear();

#if SCE_HAS_THREADS
        std::queue<std::function<void()>> emptyCallbackQueue;
        std::swap(callbackQueue_, emptyCallbackQueue);
#endif

        queueSize_.store(0);
    }

    running_ = false;
}

std::future<std::string> EventSchedulerImpl::scheduleEvent(const EventDescriptor &event,
                                                           std::chrono::microseconds delay,
                                                           std::shared_ptr<IEventTarget> target,
                                                           const std::string &sendId, const std::string &sessionId) {
    if (!isRunning()) {
        std::promise<std::string> errorPromise;
        errorPromise.set_exception(std::make_exception_ptr(std::runtime_error("EventScheduler is not running")));
        return errorPromise.get_future();
    }

    if (!target) {
        std::promise<std::string> errorPromise;
        errorPromise.set_exception(std::make_exception_ptr(std::invalid_argument("Event target cannot be null")));
        return errorPromise.get_future();
    }

#if SCE_HAS_THREADS
    {
        std::unique_lock<std::shared_mutex> lock(mutex_);
        ensureThreadsStarted();
    }
#endif

    std::string actualSendId = sendId.empty() ? generateSendId() : sendId;

    // The deadline is read off the clock the mode names. In MANUAL mode that is the
    // logical clock, and the queue is ordered by it too: ordered by a wall-clock deadline instead,
    // an event armed after the host moved the clock on would sort ahead of an older one with a
    // later logical deadline, and the older one would not be released when its time came.
    const bool manual = mode_.load(std::memory_order_acquire) == SchedulerMode::MANUAL;
    const auto currentLogicalTime = std::chrono::microseconds(logicalTime_.load(std::memory_order_acquire));
    // docs/adr/0172, D3: a send whose sender counted its delay from an instant of its
    // own names the moment it comes due on this clock (`now()`), which is its deadline
    // whatever time has passed since that instant; any other is due `delay` from now.
    const auto logicalDue = event.dueAt ? *event.dueAt : currentLogicalTime + delay;
    const auto executeAt = manual        ? logicalTimePoint(logicalDue)
                           : event.dueAt ? std::chrono::steady_clock::time_point{} + *event.dueAt
                                         : wallNow() + delay;
    uint64_t sequenceNum = eventSequenceCounter_.fetch_add(1, std::memory_order_relaxed);

    auto scheduledEvent =
        std::make_shared<ScheduledEvent>(event, executeAt, delay, target, actualSendId, sessionId, sequenceNum);

    if (manual) {
        scheduledEvent->logicalExecuteTime = logicalDue;
        SCE_LOG_DEBUG("EventSchedulerImpl: Scheduled event '{}' at logical time {}us (current: {}us, delay: {}us)",
                      event.eventName, scheduledEvent->logicalExecuteTime.count(), currentLogicalTime.count(),
                      delay.count());
    }

    auto future = scheduledEvent->sendIdPromise.get_future();
    scheduledEvent->sendIdPromise.set_value(actualSendId);

    // §scxml-6.3: ACTUAL removal of existing event (Zero Duplication pattern)
    {
        std::unique_lock<std::shared_mutex> lock(mutex_);

        // Cancel existing event with same sendId - ACTUAL removal, not lazy marking!
        auto existingIt = sendIdIndex_.find(actualSendId);
        if (existingIt != sendIdIndex_.end()) {
            SCE_LOG_DEBUG("EventSchedulerImpl: Cancelling existing event with sendId: {}", actualSendId);
            executionQueue_.erase(existingIt->second);  // ACTUAL removal from queue!
            sendIdIndex_.erase(existingIt);
            queueSize_.fetch_sub(1, std::memory_order_release);
        }

        // Insert new event into ordered map
        OrderKey key{executeAt, sequenceNum};
        auto insertResult = executionQueue_.emplace(key, scheduledEvent);

        // Store iterator for O(1) cancel lookup
        sendIdIndex_[actualSendId] = insertResult.first;
        queueSize_.fetch_add(1, std::memory_order_release);

        // Update cached next event time
        if (executeAt < nextEventTime_) {
            nextEventTime_ = executeAt;
        }
    }

    SCE_LOG_DEBUG("EventSchedulerImpl: Scheduled event '{}' with sendId '{}' for {}us delay in session '{}'",
                  event.eventName, actualSendId, delay.count(), sessionId);

#if SCE_HAS_THREADS
    timerCondition_.notify_one();
#endif

    return future;
}

bool EventSchedulerImpl::cancelEvent(const std::string &sendId, const std::string &sessionId) {
    if (sendId.empty()) {
        SCE_LOG_WARN("EventSchedulerImpl: Cannot cancel event with empty sendId");
        return false;
    }

    std::unique_lock<std::shared_mutex> lock(mutex_);

    auto it = sendIdIndex_.find(sendId);
    if (it != sendIdIndex_.end()) {
        // §scxml-6.3: Cross-session isolation
        if (!sessionId.empty() && it->second->second->sessionId != sessionId) {
            SCE_LOG_DEBUG("EventSchedulerImpl: Cross-session cancel blocked - event from '{}', cancel from '{}'",
                          it->second->second->sessionId, sessionId);
            return false;
        }

        SCE_LOG_DEBUG("EventSchedulerImpl: Cancelling event with sendId: {}", sendId);

        // §scxml-6.3: ACTUAL removal (Zero Duplication pattern)
        executionQueue_.erase(it->second);  // ACTUAL removal from queue!
        sendIdIndex_.erase(it);
        queueSize_.fetch_sub(1, std::memory_order_release);

#if SCE_HAS_THREADS
        timerCondition_.notify_one();
#endif
        return true;
    }

    SCE_LOG_DEBUG("EventSchedulerImpl: Event with sendId '{}' not found", sendId);
    return false;
}

size_t EventSchedulerImpl::cancelEventsForSession(const std::string &sessionId) {
    if (sessionId.empty()) {
        SCE_LOG_WARN("EventSchedulerImpl: Cannot cancel events for empty sessionId");
        return 0;
    }

    std::unique_lock<std::shared_mutex> lock(mutex_);

    size_t cancelledCount = 0;

    // Collect sendIds to cancel (can't modify while iterating)
    std::vector<std::string> sendIdsToCancel;
    for (const auto &[sendId, queueIt] : sendIdIndex_) {
        if (queueIt->second->sessionId == sessionId) {
            sendIdsToCancel.push_back(sendId);
        }
    }

    // §scxml-6.3: ACTUAL removal for each event
    for (const auto &sendId : sendIdsToCancel) {
        auto indexIt = sendIdIndex_.find(sendId);
        if (indexIt != sendIdIndex_.end()) {
            SCE_LOG_DEBUG("EventSchedulerImpl: Cancelling event with sendId '{}' for session '{}'", sendId, sessionId);
            executionQueue_.erase(indexIt->second);  // ACTUAL removal!
            sendIdIndex_.erase(indexIt);
            queueSize_.fetch_sub(1, std::memory_order_release);
            cancelledCount++;
        }
    }

    if (cancelledCount > 0) {
        SCE_LOG_DEBUG("EventSchedulerImpl: Cancelled {} events for session '{}'", cancelledCount, sessionId);
#if SCE_HAS_THREADS
        timerCondition_.notify_one();
#endif
    }

    return cancelledCount;
}

bool EventSchedulerImpl::hasEvent(const std::string &sendId) const {
    if (sendId.empty()) {
        return false;
    }

    std::shared_lock<std::shared_mutex> lock(mutex_);
    return sendIdIndex_.find(sendId) != sendIdIndex_.end();
}

size_t EventSchedulerImpl::getScheduledEventCount() const {
    std::shared_lock<std::shared_mutex> lock(mutex_);
    return sendIdIndex_.size();
}

void EventSchedulerImpl::requestThreadsStop() {
    // Each flag is read by a wait's predicate under that wait's mutex, so each
    // is stored under it. A waiter reads its predicate and only then blocks; a
    // flag stored without the mutex can land between those two steps, its
    // notification with it, and the waiter then sleeps through the stop — the
    // join that follows never returns. Being atomic does not prevent that: the
    // race is about ordering against the wait, not about tearing. It hung a
    // join in EventDispatcherBase::stop (2026-08-16) and in the script
    // executor's shutdown (2026-09-25), each fixed where it was measured.
    {
        std::unique_lock<std::shared_mutex> lock(mutex_);
        shutdownRequested_ = true;
    }
#if SCE_HAS_THREADS
    {
        std::lock_guard<std::mutex> lock(callbackQueueMutex_);
        callbackShutdownRequested_ = true;
    }
#endif
}

void EventSchedulerImpl::shutdown(bool waitForCompletion) {
    bool alreadyShutdown = !running_.exchange(false);

    if (!alreadyShutdown) {
        SCE_LOG_DEBUG("EventSchedulerImpl: Shutting down scheduler (waitForCompletion={})", waitForCompletion);
    }

    requestThreadsStop();

#if SCE_HAS_THREADS
    callbackCondition_.notify_all();

    bool calledFromSchedulerThread = isInSchedulerThread_;

    if (!calledFromSchedulerThread && waitForCompletion) {
        for (auto &thread : callbackThreads_) {
            if (thread.joinable()) {
                thread.join();
            }
        }
    }

    timerCondition_.notify_all();

    if (!calledFromSchedulerThread && waitForCompletion && timerThread_.joinable()) {
        timerThread_.join();
    }
#endif

    {
        std::unique_lock<std::shared_mutex> lock(mutex_);
        size_t cancelledCount = sendIdIndex_.size();
        sendIdIndex_.clear();
        executionQueue_.clear();
        queueSize_.store(0, std::memory_order_release);

        if (cancelledCount > 0) {
            SCE_LOG_DEBUG("EventSchedulerImpl: Cancelled {} pending events during shutdown", cancelledCount);
        }
    }

#if SCE_HAS_THREADS
    {
        // The per-session queues are the callback workers' to read, so they are cleared under
        // the lock the workers hold, with the tasks that would have drained them.
        std::unique_lock<std::mutex> callbackLock(callbackQueueMutex_);
        while (!callbackQueue_.empty()) {
            callbackQueue_.pop();
        }
        sessionQueues_.clear();
        sessionExecuting_.clear();
    }
#else
    sessionQueues_.clear();
    sessionExecuting_.clear();
#endif

    SCE_LOG_DEBUG("EventSchedulerImpl: Scheduler shutdown complete");
}

bool EventSchedulerImpl::isRunning() const {
    return running_;
}

void EventSchedulerImpl::executeSessionEventsSync(
    const std::unordered_map<std::string, std::vector<ScheduledEventPtr>> &sessionEventGroups,
    const std::string &context) {
    for (auto &[sessionId, sessionEvents] : sessionEventGroups) {
        SCE_LOG_DEBUG("EventSchedulerImpl: {} processing {} events for session '{}'", context, sessionEvents.size(),
                      sessionId);

        for (auto &eventPtr : sessionEvents) {
            executeScheduledEvent(eventPtr, sessionId, context);
        }
    }
}

void EventSchedulerImpl::executeScheduledEvent(const ScheduledEventPtr &eventPtr, const std::string &sessionId,
                                               const std::string &context) {
    if (!eventPtr) {
        SCE_LOG_ERROR("EventSchedulerImpl: NULL shared_ptr in session '{}'", sessionId);
        return;
    }

    // The name is read before the event is moved out: the log lines below name it.
    const std::string eventName = eventPtr->event.eventName;
    try {
        SCE_LOG_DEBUG("EventSchedulerImpl: {} executing event '{}' in session '{}' at logical time {}us", context,
                      eventName, sessionId, eventPtr->logicalExecuteTime.count());

        EventDescriptor eventWithTimestamp = std::move(eventPtr->event);
        eventWithTimestamp.logicalExecuteTime = eventPtr->logicalExecuteTime;
        // docs/adr/0172, D3: for a send a document delayed, the moment it came due, on
        // the clock `now()` reads, which the session that armed it holds it to: a
        // turn takes only what was due at the reading it opened with. An entry armed
        // with no delay (a platform event queued through the scheduler) is no delayed
        // send, and carries none.
        if (eventPtr->originalDelay.count() > 0) {
            eventWithTimestamp.dueAt = dueOf(*eventPtr, mode_.load(std::memory_order_acquire) == SchedulerMode::MANUAL);
        } else {
            eventWithTimestamp.dueAt.reset();
        }

        bool success = executionCallback_(eventWithTimestamp, eventPtr->target, eventPtr->sendId);

        if (success) {
            SCE_LOG_DEBUG("EventSchedulerImpl: Event '{}' executed successfully", eventName);
        } else {
            SCE_LOG_WARN("EventSchedulerImpl: Event '{}' execution failed", eventName);
        }

    } catch (const std::exception &e) {
        SCE_LOG_ERROR("EventSchedulerImpl: Error executing event '{}': {}", eventName, e.what());
    }
}

size_t EventSchedulerImpl::processReadyEvents() {
    std::vector<ScheduledEventPtr> readyEvents;
    auto now = wallNow();

    std::unique_lock<std::shared_mutex> lock(mutex_);

    // Process events from ordered map (no cancelled flag check needed - actual deletion!)
    while (!executionQueue_.empty()) {
        auto it = executionQueue_.begin();
        auto &scheduledEvent = it->second;

        // §scxml-6.2.3: Check delayed-event readiness (dispatch only when delay interval elapses)
        if (mode_.load(std::memory_order_acquire) == SchedulerMode::AUTOMATIC) {
            if (it->first.executeAt > now) {
                break;  // Event not ready yet
            }
        } else {
            auto currentLogicalTime = std::chrono::microseconds(logicalTime_.load(std::memory_order_acquire));
            if (scheduledEvent->logicalExecuteTime > currentLogicalTime) {
                SCE_LOG_DEBUG("EventSchedulerImpl: Event '{}' not ready - logical time {}us < scheduled {}us",
                              scheduledEvent->event.eventName, currentLogicalTime.count(),
                              scheduledEvent->logicalExecuteTime.count());
                break;
            }
            SCE_LOG_DEBUG("EventSchedulerImpl: Event '{}' ready - logical time {}us >= scheduled {}us",
                          scheduledEvent->event.eventName, currentLogicalTime.count(),
                          scheduledEvent->logicalExecuteTime.count());
        }

        // Event is ready - collect and remove
        readyEvents.push_back(scheduledEvent);
        sendIdIndex_.erase(scheduledEvent->sendId);
        executionQueue_.erase(it);
        queueSize_.fetch_sub(1, std::memory_order_release);
    }

    lock.unlock();

    // Group events by session
    std::unordered_map<std::string, std::vector<ScheduledEventPtr>> sessionEventGroups;
    for (auto &event : readyEvents) {
        sessionEventGroups[event->sessionId].emplace_back(event);
    }

#if !SCE_HAS_THREADS
    executeSessionEventsSync(sessionEventGroups, "Host-driven");
#else
    if (mode_.load(std::memory_order_acquire) == SchedulerMode::MANUAL) {
        executeSessionEventsSync(sessionEventGroups, "MANUAL mode");
    } else {
        // §scxml-6.2.3: a session's events run in the order they fell due, not in the order two
        // workers happen to pick up two batches: the batch of one timer wake-up can be taken by
        // a worker while the next wake-up's batch for the same session is taken by the other.
        for (auto &[sessionId, sessionEvents] : sessionEventGroups) {
            if (!sessionEvents.empty()) {
                enqueueSessionEvents(sessionId, std::move(sessionEvents));
            }
        }
    }
#endif

    return readyEvents.size();
}

#if SCE_HAS_THREADS
void EventSchedulerImpl::enqueueSessionEvents(const std::string &sessionId, std::vector<ScheduledEventPtr> &&events) {
    bool startDrain = false;
    {
        std::lock_guard<std::mutex> lock(callbackQueueMutex_);

        auto &pending = sessionQueues_[sessionId];
        for (auto &event : events) {
            pending.push(std::move(event));
        }

        // A drain that is running takes what was just added: it only stops when it finds the
        // queue empty under this lock, so nothing is left behind for want of a second drain.
        bool &executing = sessionExecuting_[sessionId];
        if (!executing) {
            executing = true;
            startDrain = true;
            callbackQueue_.push([this, sessionId]() { drainSession(sessionId); });
        }
    }

    if (startDrain) {
        callbackCondition_.notify_one();
    }
}

void EventSchedulerImpl::drainSession(const std::string &sessionId) {
    for (;;) {
        ScheduledEventPtr next;
        {
            std::lock_guard<std::mutex> lock(callbackQueueMutex_);

            auto queueIt = sessionQueues_.find(sessionId);
            if (callbackShutdownRequested_.load() || queueIt == sessionQueues_.end() || queueIt->second.empty()) {
                // The session has nothing left, or the scheduler is stopping and what is
                // queued is cancelled with the rest of the schedule.
                sessionQueues_.erase(sessionId);
                sessionExecuting_.erase(sessionId);
                return;
            }

            next = std::move(queueIt->second.front());
            queueIt->second.pop();
        }

        // Outside the lock: the callback may schedule, cancel or shut down.
        executeScheduledEvent(next, sessionId, "Callback worker");
    }
}

void EventSchedulerImpl::timerThreadMain() {
    isInSchedulerThread_ = true;

    SCE_LOG_DEBUG("EventSchedulerImpl: Timer thread started");

    while (!shutdownRequested_) {
        std::unique_lock<std::shared_mutex> lock(mutex_);

        // §scxml-6.2: MANUAL mode means an explicit `forcePoll()` owns when a
        // delayed event fires, so this thread has nothing to do — a wall-clock
        // deadline is not what decides readiness here, the logical clock is.
        //
        // Parking is not an optimisation. Left running, this loop does two
        // things that break the mode:
        //
        //   - it SPINS. `processReadyEvents()` returns 0 while the logical
        //     clock is behind, and the wait above is skipped once the wall
        //     clock has passed the deadline, so the loop turns as fast as the
        //     CPU allows. Measured 2026-08-15: 233,661 iterations in the 200 ms
        //     one queued event sat there, on one core, for every stepped
        //     document with a `<send delay>`.
        //   - it RACES. The instant `forcePoll()` advances the logical clock,
        //     this thread's next turn finds the event ready too and can take it
        //     first — leaving `forcePoll()` to report that it polled nothing
        //     while the event has in fact just executed, on another thread, in
        //     no step. That is what made `ComprehensiveInteractiveTests` red
        //     only under load and on a different case each run.
        if (mode_.load(std::memory_order_acquire) == SchedulerMode::MANUAL) {
            timerCondition_.wait(lock, [&] {
                return shutdownRequested_.load() || mode_.load(std::memory_order_acquire) != SchedulerMode::MANUAL;
            });
            if (shutdownRequested_) {
                break;
            }
            continue;
        }

        // Update cached next event time from ordered map
        if (!executionQueue_.empty()) {
            nextEventTime_ = executionQueue_.begin()->first.executeAt;
        } else {
            nextEventTime_ = std::chrono::steady_clock::time_point::max();
        }
        auto nextExecutionTime = nextEventTime_;

        if (nextExecutionTime == std::chrono::steady_clock::time_point::max()) {
            SCE_LOG_DEBUG("EventSchedulerImpl: No events scheduled, waiting for notification");
            timerCondition_.wait(lock, [&] { return shutdownRequested_.load() || !executionQueue_.empty(); });
        } else {
            auto now = wallNow();
            if (nextExecutionTime > now) {
                auto waitTime = std::chrono::duration_cast<std::chrono::microseconds>(nextExecutionTime - now);
                SCE_LOG_DEBUG("EventSchedulerImpl: Waiting {}us for next event", waitTime.count());

                if (clockSource_) {
                    // A clock a host owns moves when the host says so (`clockAdvanced`),
                    // not with the wall, so the wait is for that word and not for a
                    // moment of the steady clock.
                    timerCondition_.wait(lock, [&] {
                        return shutdownRequested_.load() || nextEventTime_ < nextExecutionTime ||
                               wallNow() >= nextExecutionTime ||
                               mode_.load(std::memory_order_acquire) == SchedulerMode::MANUAL;
                    });
                } else {
                    timerCondition_.wait_until(lock, nextExecutionTime, [&] {
                        return shutdownRequested_.load() || nextEventTime_ < nextExecutionTime;
                    });
                }
            }
        }

        if (shutdownRequested_) {
            break;
        }

        lock.unlock();

        size_t processedCount = processReadyEvents();
        if (processedCount > 0) {
            SCE_LOG_DEBUG("EventSchedulerImpl: Processed {} ready events", processedCount);
        }
    }

    SCE_LOG_DEBUG("EventSchedulerImpl: Timer thread stopped");
}

void EventSchedulerImpl::ensureThreadsStarted() {
    std::call_once(threadsStartedFlag_, [this]() {
        SCE_LOG_DEBUG("EventSchedulerImpl: Starting threads lazily to prevent constructor deadlock");

        for (size_t i = 0; i < CALLBACK_THREAD_POOL_SIZE; ++i) {
            callbackThreads_.emplace_back(&EventSchedulerImpl::callbackWorker, this);
        }

        timerThread_ = std::thread(&EventSchedulerImpl::timerThreadMain, this);

        SCE_LOG_DEBUG("EventSchedulerImpl: All threads started successfully");
    });
}

void EventSchedulerImpl::callbackWorker() {
    isInSchedulerThread_ = true;

    SCE_LOG_DEBUG("EventSchedulerImpl: Callback worker thread started");

    while (!callbackShutdownRequested_) {
        std::unique_lock<std::mutex> lock(callbackQueueMutex_);

        callbackCondition_.wait(lock, [this] { return !callbackQueue_.empty() || callbackShutdownRequested_.load(); });

        if (callbackShutdownRequested_) {
            break;
        }

        if (!callbackQueue_.empty()) {
            auto task = std::move(callbackQueue_.front());
            callbackQueue_.pop();
            lock.unlock();

            try {
                task();
            } catch (const std::exception &e) {
                SCE_LOG_ERROR("EventSchedulerImpl: Exception in callback worker: {}", e.what());
            } catch (...) {
                SCE_LOG_ERROR("EventSchedulerImpl: Unknown exception in callback worker");
            }
        }
    }

    SCE_LOG_DEBUG("EventSchedulerImpl: Callback worker thread stopped");
}

thread_local bool EventSchedulerImpl::isInSchedulerThread_ = false;

#else  // !SCE_HAS_THREADS

size_t EventSchedulerImpl::poll() {
    if (!isRunning()) {
        return 0;
    }

    return processReadyEvents();
}

#endif  // SCE_HAS_THREADS

std::string EventSchedulerImpl::generateSendId() {
    return UniqueIdGenerator::generateSendId();
}

std::chrono::steady_clock::time_point EventSchedulerImpl::getNextExecutionTime() const {
    std::shared_lock<std::shared_mutex> lock(mutex_);
    return getNextExecutionTimeUnlocked();
}

std::chrono::steady_clock::time_point EventSchedulerImpl::getNextExecutionTimeUnlocked() const {
    if (executionQueue_.empty()) {
        return std::chrono::steady_clock::time_point::max();
    }
    return executionQueue_.begin()->first.executeAt;
}

std::chrono::steady_clock::time_point EventSchedulerImpl::wallNow() const {
    if (clockSource_) {
        return std::chrono::steady_clock::time_point{} + clockSource_();
    }
    return std::chrono::steady_clock::now();
}

std::chrono::microseconds EventSchedulerImpl::dueOf(const ScheduledEvent &entry, bool manual) {
    if (manual) {
        return entry.logicalExecuteTime;
    }
    // Whole microseconds, rounded down: the reading of a turn opened once the entry
    // was released, also rounded down, is never below it.
    return std::chrono::duration_cast<std::chrono::microseconds>(entry.executeAt.time_since_epoch());
}

void EventSchedulerImpl::setClockSource(ClockSource source) {
    std::unique_lock<std::shared_mutex> lock(mutex_);
    clockSource_ = std::move(source);
}

void EventSchedulerImpl::clockAdvanced() {
#if SCE_HAS_THREADS
    {
        // Taken and released so the timer thread is either before its predicate,
        // and reads the new time, or waiting, and is woken: no word is lost between.
        std::unique_lock<std::shared_mutex> lock(mutex_);
    }
    timerCondition_.notify_all();
#endif
}

std::vector<ScheduledEventInfo> EventSchedulerImpl::getScheduledEvents() const {
    std::vector<ScheduledEventInfo> result;
    const bool manual = mode_.load(std::memory_order_acquire) == SchedulerMode::MANUAL;
    const auto now = wallNow();
    const auto logicalNow = std::chrono::microseconds(logicalTime_.load(std::memory_order_acquire));

    std::shared_lock<std::shared_mutex> lock(mutex_);

    // Iterate through ordered map (already sorted by time)
    for (const auto &[key, event] : executionQueue_) {
        // In MANUAL mode the time left is what the logical clock has yet to cover.
        // Otherwise the wait left, rounded up to the next whole microsecond, so an
        // entry armed again with it comes due no earlier than it would have.
        const auto remaining = manual ? std::max(std::chrono::microseconds(0), event->logicalExecuteTime - logicalNow)
                                      : std::chrono::ceil<std::chrono::microseconds>(event->executeAt - now);

        result.push_back({event->event.eventName, event->sendId, remaining, event->originalDelay, event->sessionId,
                          event->event.target, event->event.type, event->event.data, event->event.content,
                          event->event.params});
    }

    return result;
}

void EventSchedulerImpl::setMode(SchedulerMode mode) {
    {
        // The parked timer thread reads the mode in its wait predicate under
        // `mutex_`, so it is stored under it, for the reason
        // `requestThreadsStop` gives: stored without it, a switch back to
        // AUTOMATIC could leave that thread parked, and the events already
        // queued unfired until something else happened to wake it.
        std::unique_lock<std::shared_mutex> lock(mutex_);
        mode_.store(mode, std::memory_order_release);
    }
    SCE_LOG_INFO("EventSchedulerImpl: Scheduler mode set to {}",
                 mode == SchedulerMode::AUTOMATIC ? "AUTOMATIC" : "MANUAL");
#if SCE_HAS_THREADS
    // The timer thread parks itself while the mode is MANUAL (see
    // `timerThreadMain`). Waking it is what lets a switch back to AUTOMATIC
    // take effect on events that are already queued, rather than at whatever
    // moment the next `scheduleEvent` happens to notify.
    timerCondition_.notify_all();
#endif
}

SchedulerMode EventSchedulerImpl::getMode() const {
    return mode_.load(std::memory_order_acquire);
}

size_t EventSchedulerImpl::forcePoll() {
    if (!isRunning()) {
        return 0;
    }

    if (mode_.load(std::memory_order_acquire) == SchedulerMode::MANUAL) {
        std::shared_lock<std::shared_mutex> lock(mutex_);

        if (!executionQueue_.empty()) {
            auto nextEvent = executionQueue_.begin()->second;
            auto newLogicalTime = nextEvent->logicalExecuteTime.count();
            auto oldLogicalTime = logicalTime_.exchange(newLogicalTime, std::memory_order_release);

            SCE_LOG_DEBUG(
                "EventSchedulerImpl: MANUAL mode - advanced logical time from {}us to {}us (next event: '{}')",
                oldLogicalTime, newLogicalTime, nextEvent->event.eventName);
        } else {
            SCE_LOG_DEBUG("EventSchedulerImpl: MANUAL mode - no scheduled events, logical time unchanged at {}us",
                          logicalTime_.load(std::memory_order_acquire));
        }
    }

    SCE_LOG_DEBUG("EventSchedulerImpl: forcePoll() called - processing ready events");
    return processReadyEvents();
}

size_t EventSchedulerImpl::advanceTime(std::chrono::microseconds delta) {
    if (!isRunning()) {
        return 0;
    }
    if (mode_.load(std::memory_order_acquire) != SchedulerMode::MANUAL) {
        SCE_LOG_ERROR("EventSchedulerImpl: advanceTime() needs SchedulerMode::MANUAL; in AUTOMATIC mode the "
                      "wall clock owns time and the host cannot move it");
        return 0;
    }
    if (delta.count() < 0) {
        SCE_LOG_ERROR("EventSchedulerImpl: advanceTime() cannot move the logical clock back by {}us", -delta.count());
        return 0;
    }

    const auto oldLogicalTime = logicalTime_.fetch_add(delta.count(), std::memory_order_acq_rel);
    SCE_LOG_DEBUG("EventSchedulerImpl: MANUAL mode - advanced logical time from {}us by {}us", oldLogicalTime,
                  delta.count());
    return processReadyEvents();
}

std::chrono::microseconds EventSchedulerImpl::getLogicalTime() const {
    return std::chrono::microseconds(logicalTime_.load(std::memory_order_acquire));
}

std::chrono::microseconds EventSchedulerImpl::now() const {
    // The clock `scheduleEvent` counts a delay from, in the mode it reads it in.
    if (mode_.load(std::memory_order_acquire) == SchedulerMode::MANUAL) {
        return getLogicalTime();
    }
    return std::chrono::duration_cast<std::chrono::microseconds>(wallNow().time_since_epoch());
}

void EventSchedulerImpl::setLogicalTime(std::chrono::microseconds time) {
    auto oldTime = logicalTime_.exchange(time.count(), std::memory_order_release);
    SCE_LOG_DEBUG("EventSchedulerImpl: Logical time set from {}us to {}us (snapshot restoration)", oldTime,
                  time.count());
}

}  // namespace SCE
