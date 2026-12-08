// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#pragma once

#include "IEventDispatcher.h"
#include "IEventTarget.h"
#include "common/ThreadSupport.h"
#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <mutex>
#include <queue>
#include <shared_mutex>
#include <string>
#include <thread>
#include <unordered_map>
#include <vector>

namespace SCE {

/**
 * @brief Concrete implementation of IEventScheduler (Push-based, thread-safe)
 *
 * This implementation provides thread-safe event scheduling using a dedicated
 * timer thread and condition variables for precise timing. It maintains an
 * internal map of scheduled events and automatically generates unique send IDs.
 *
 * Key features:
 * - Thread-safe operations with mutex protection
 * - Precise timing using std::chrono and condition variables
 * - Automatic send ID generation with collision avoidance
 * - Proper resource cleanup on shutdown
 * - W3C SCXML compliant behavior: ACTUAL event removal on cancel (not lazy)
 *
 * Design: Uses std::map instead of priority_queue for O(log n) actual deletion
 *
 * Zero Duplication Strategy:
 * - SAME ALGORITHM as SchedulerQueueCore: std::map<OrderKey, Entry> + sendIdIndex_
 * - SEPARATE IMPLEMENTATION due to complexity difference:
 *   - Thread-safety (mutex, condition_variable)
 *   - Session management (sessionQueues_, sessionExecuting_)
 *   - Async promise handling (sendIdPromise)
 *   - MANUAL mode logical time support
 *   - Callback thread pool
 * - PullScheduler: Lightweight wrapper around SchedulerQueueCore (single-threaded)
 * - EventSchedulerImpl: Full-featured push-based scheduler (multi-threaded)
 */
class EventSchedulerImpl : public IEventScheduler {
public:
    explicit EventSchedulerImpl(EventExecutionCallback executionCallback);
    virtual ~EventSchedulerImpl();

    // IEventScheduler implementation
    std::future<std::string> scheduleEvent(const EventDescriptor &event, std::chrono::microseconds delay,
                                           std::shared_ptr<IEventTarget> target, const std::string &sendId = "",
                                           const std::string &sessionId = "") override;

    std::chrono::microseconds now() const override;

    bool cancelEvent(const std::string &sendId, const std::string &sessionId = "") override;
    size_t cancelEventsForSession(const std::string &sessionId) override;
    bool hasEvent(const std::string &sendId) const override;
    size_t getScheduledEventCount() const override;
    void shutdown(bool waitForCompletion = true) override;
    bool isRunning() const override;
    std::vector<ScheduledEventInfo> getScheduledEvents() const override;
    void setMode(SchedulerMode mode) override;
    SchedulerMode getMode() const override;
    size_t forcePoll() override;

    std::chrono::microseconds getLogicalTime() const;
    void setLogicalTime(std::chrono::microseconds time);

    /// What the AUTOMATIC-mode clock reads, in microseconds since its origin: the
    /// precision a delay is read to (docs/adr/0134).
    using ClockSource = std::function<std::chrono::microseconds()>;

    /**
     * @brief Read AUTOMATIC-mode time off `source` rather than the steady clock
     *
     * The wall-clock path whole — a deadline armed as `now() + delay`, what is due
     * judged against `now()`, the timer thread's wait — with time a host owns, as
     * a generated engine is handed `SceClock::SourceUs`: a test moves time by the
     * amount it names and the verdict depends on nothing the machine it runs on
     * does. `source` must not go backwards, and its owner calls `clockAdvanced()`
     * each time it moves it on, which is what wakes the timer thread to release
     * what fell due. Set before the first `scheduleEvent`.
     */
    void setClockSource(ClockSource source);

    /**
     * @brief The clock source moved on: release what fell due by its new reading
     */
    void clockAdvanced();

    /**
     * @brief Move the MANUAL-mode logical clock on by `delta` and release what fell due
     *
     * The host-owned counterpart of the wall clock: a delayed send armed with
     * `<send delay>` fires once the clock has covered its delay, however long
     * the host took to get there. `forcePoll()` jumps to the next deadline
     * whatever it is; this moves time by the amount the caller names, to the
     * microsecond, which is what a simulation or a replay of a recorded run
     * has to say.
     *
     * Events run on the calling thread, in the order of their deadlines.
     * Needs `SchedulerMode::MANUAL`: in AUTOMATIC mode the wall clock owns
     * time, and the call is refused (logged, returns 0). The clock does not
     * move backwards (use `setLogicalTime` to restore a snapshot).
     *
     * @return Number of events released
     */
    size_t advanceTime(std::chrono::microseconds delta);

#if !SCE_HAS_THREADS
    /**
     * @brief Release what fell due, on the calling thread (host-driven model)
     *
     * A build without threads has no timer thread to do it
     * (common/ThreadSupport.h): the machine's thread calls this when it
     * looks for work.
     */
    size_t poll();
#endif

private:
    /**
     * @brief Internal structure for scheduled events
     *
     * Note: No 'cancelled' flag - §scxml-6.3 compliance via ACTUAL deletion
     */
    struct ScheduledEvent {
        EventDescriptor event;
        std::chrono::steady_clock::time_point executeAt;
        std::chrono::microseconds originalDelay;
        std::shared_ptr<IEventTarget> target;
        std::promise<std::string> sendIdPromise;
        std::string sendId;
        std::string sessionId;
        uint64_t sequenceNumber = 0;
        std::chrono::microseconds logicalExecuteTime{0};

        ScheduledEvent(const EventDescriptor &evt, std::chrono::steady_clock::time_point execTime,
                       std::chrono::microseconds origDelay, std::shared_ptr<IEventTarget> tgt, const std::string &id,
                       const std::string &sessId, uint64_t seqNum)
            : event(evt), executeAt(execTime), originalDelay(origDelay), target(std::move(tgt)), sendId(id),
              sessionId(sessId), sequenceNumber(seqNum) {}
    };

    /**
     * @brief Key for std::map ordering (executeAt, sequenceNumber)
     *
     * Zero Duplication: Same pattern as SchedulerQueueCore::OrderKey
     */
    struct OrderKey {
        std::chrono::steady_clock::time_point executeAt;
        uint64_t sequenceNumber;

        bool operator<(const OrderKey &other) const {
            if (executeAt != other.executeAt) {
                return executeAt < other.executeAt;
            }
            return sequenceNumber < other.sequenceNumber;
        }
    };

    using ScheduledEventPtr = std::shared_ptr<ScheduledEvent>;
    using ExecutionQueueType = std::map<OrderKey, ScheduledEventPtr>;
    using QueueIterator = ExecutionQueueType::iterator;

    /// The point of the queue's ordering a logical (MANUAL-mode) deadline stands at. The queue is
    /// keyed by time_point either way; in MANUAL mode the point is the logical deadline measured
    /// from the clock's epoch, so the order is the order of logical deadlines and no wall reading
    /// enters it.
    static std::chrono::steady_clock::time_point logicalTimePoint(std::chrono::microseconds logical) {
        return std::chrono::steady_clock::time_point{} + logical;
    }

    size_t processReadyEvents();

    /// What the AUTOMATIC-mode clock reads now: `clockSource_` where one is set,
    /// the steady clock otherwise, as a point on the queue's time base.
    std::chrono::steady_clock::time_point wallNow() const;

    /// The moment an entry comes due, in microseconds on the clock `now()` reads:
    /// its logical deadline in MANUAL mode, its deadline's whole microseconds
    /// otherwise.
    static std::chrono::microseconds dueOf(const ScheduledEvent &entry, bool manual);
    void requestThreadsStop();
    std::string generateSendId();
    std::chrono::steady_clock::time_point getNextExecutionTime() const;
    std::chrono::steady_clock::time_point getNextExecutionTimeUnlocked() const;

    void
    executeSessionEventsSync(const std::unordered_map<std::string, std::vector<ScheduledEventPtr>> &sessionEventGroups,
                             const std::string &context);

    /// Hand one event that fell due to the execution callback. The one place an
    /// event leaves the scheduler, so the synchronous and the threaded paths
    /// cannot disagree about what executing one means.
    void executeScheduledEvent(const ScheduledEventPtr &eventPtr, const std::string &sessionId,
                               const std::string &context);

#if SCE_HAS_THREADS
    void timerThreadMain();
    void callbackWorker();
    void ensureThreadsStarted();

    /// Append the events of `sessionId` that just fell due, in the order they fell due,
    /// to that session's own queue, and start a drain when none is running for it.
    void enqueueSessionEvents(const std::string &sessionId, std::vector<ScheduledEventPtr> &&events);

    /// Execute `sessionId`'s queued events one at a time until the queue is empty.
    /// Runs on a callback worker; at most one drain per session exists at any moment.
    void drainSession(const std::string &sessionId);
#endif

    // Thread safety: Single mutex for both queue and index (always modified together)
    mutable std::shared_mutex mutex_;
#if SCE_HAS_THREADS
    std::condition_variable_any timerCondition_;
#endif

    std::chrono::steady_clock::time_point nextEventTime_{std::chrono::steady_clock::time_point::max()};
    std::atomic<size_t> queueSize_{0};

    // Event storage: std::map for O(log n) actual deletion (§scxml-6.3 compliance)
    // Zero Duplication: Same pattern as SchedulerQueueCore
    ExecutionQueueType executionQueue_;
    std::unordered_map<std::string, QueueIterator> sendIdIndex_;

    // Per-session sequential execution: the events of one session that fell due run one at a
    // time, in the order they fell due, on whichever callback worker takes the session. Two
    // workers never execute the same session's events at once, so an event that fell due
    // later cannot be delivered before one that fell due earlier. Sessions are independent of
    // one another and still run in parallel.
    //
    // Guarded by callbackQueueMutex_, the lock the callback workers wait on, and not by
    // mutex_: handing a session its next event must not wait for the schedule.
    std::unordered_map<std::string, std::queue<ScheduledEventPtr>> sessionQueues_;
    std::unordered_map<std::string, bool> sessionExecuting_;

#if !SCE_HAS_THREADS
    std::atomic<bool> shutdownRequested_{false};
    std::atomic<bool> running_{false};
#else
    std::thread timerThread_;
    std::atomic<bool> shutdownRequested_{false};

    static constexpr size_t CALLBACK_THREAD_POOL_SIZE = 2;
    std::vector<std::thread> callbackThreads_;
    std::queue<std::function<void()>> callbackQueue_;
    std::mutex callbackQueueMutex_;
    std::condition_variable callbackCondition_;
    std::atomic<bool> callbackShutdownRequested_{false};
    std::atomic<bool> running_{false};

    static thread_local bool isInSchedulerThread_;
    std::once_flag threadsStartedFlag_;
#endif

    std::atomic<uint64_t> eventSequenceCounter_{0};
    EventExecutionCallback executionCallback_;
    std::atomic<SchedulerMode> mode_{SchedulerMode::AUTOMATIC};
    std::atomic<std::chrono::microseconds::rep> logicalTime_{0};
    /// The AUTOMATIC-mode clock a host owns (`setClockSource`), empty for the
    /// steady clock.
    ClockSource clockSource_;
};

}  // namespace SCE
