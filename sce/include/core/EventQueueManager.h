// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#ifndef SCE_CPP_CORE_EVENT_QUEUE_MANAGER_H
#define SCE_CPP_CORE_EVENT_QUEUE_MANAGER_H

#include <deque>
#include <functional>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#ifdef SCE_THREAD_SAFE
#include <mutex>
#endif

namespace SCE::Core {

/**
 * @brief §scxml-3.13: Internal Event Queue Management
 *
 * This class implements the W3C SCXML internal event queue semantics.
 * Internal events are placed at the back of the queue and processed
 * in FIFO order before external events (macrostep completion).
 *
 * Design Goals:
 * - Single source of truth for event queue logic
 * - Shared between static and interpreter engines
 * - Zero overhead when not used (inline methods)
 * - Template-based for type safety
 * - Optional thread safety via SCE_THREAD_SAFE build flag
 *
 * Thread Safety:
 * - When SCE_THREAD_SAFE is defined, all operations are protected by mutex
 * - Allows safe event submission from multiple threads
 * - The lock is held only while the queue itself is read or changed, never
 *   while code the caller passed in runs (processAll's handler)
 * - Zero overhead when thread safety is disabled (default)
 *
 * W3C SCXML References:
 * - Section 3.12.1: Internal Events
 * - §scxml-D: Algorithm for SCXML Interpretation
 */
template <typename EventType = std::string> class EventQueueManager {
public:
    /**
     * @brief Raise an internal event (§scxml-D-mainEventLoop)
     *
     * Internal events are placed at the back of the internal event queue.
     * They are processed before external events but after currently queued
     * internal events (FIFO ordering).
     *
     * Thread-safe when SCE_THREAD_SAFE is enabled.
     *
     * @param event Event to raise internally
     */
    void raise(const EventType &event) {
#ifdef SCE_THREAD_SAFE
        std::lock_guard<std::mutex> lock(mutex_);
#endif
        queue_.push_back(event);
    }

    /**
     * @brief Check if internal queue has events
     *
     * Thread-safe when SCE_THREAD_SAFE is enabled.
     *
     * @return true if queue is not empty
     */
    bool hasEvents() const {
#ifdef SCE_THREAD_SAFE
        std::lock_guard<std::mutex> lock(mutex_);
#endif
        return !queue_.empty();
    }

    /**
     * @brief Get number of queued events
     *
     * Thread-safe when SCE_THREAD_SAFE is enabled.
     *
     * @return Number of events in queue
     */
    size_t size() const {
#ifdef SCE_THREAD_SAFE
        std::lock_guard<std::mutex> lock(mutex_);
#endif
        return queue_.size();
    }

    /**
     * @brief Pop next internal event from queue (FIFO)
     *
     * Thread-safe when SCE_THREAD_SAFE is enabled.
     *
     * @return Next event from front of queue
     * @throws std::runtime_error if queue is empty
     */
    EventType pop() {
#ifdef SCE_THREAD_SAFE
        std::lock_guard<std::mutex> lock(mutex_);
#endif
        if (queue_.empty()) {
            throw std::runtime_error("EventQueueManager: Cannot pop from empty queue");
        }
        EventType event = queue_.front();
        queue_.pop_front();
        return event;
    }

    /**
     * @brief The event at the front of the queue, left where it is
     *
     * A cut of the external-event budget reports the event it declined to take
     * (ARCHITECTURE.md "External-Event Budget") and has to read it without
     * taking it. Returned by value so no reference outlives the lock.
     *
     * Thread-safe when SCE_THREAD_SAFE is enabled.
     *
     * @return Copy of the next event
     * @throws std::runtime_error if queue is empty
     */
    EventType front() const {
#ifdef SCE_THREAD_SAFE
        std::lock_guard<std::mutex> lock(mutex_);
#endif
        if (queue_.empty()) {
            throw std::runtime_error("EventQueueManager: Cannot read the front of an empty queue");
        }
        return queue_.front();
    }

    /**
     * @brief Every queued event, oldest first, left where it is
     *
     * What a save writes (docs/adr/0045). Copies, so no reference outlives the lock.
     *
     * Thread-safe when SCE_THREAD_SAFE is enabled.
     */
    std::vector<EventType> snapshot() const {
#ifdef SCE_THREAD_SAFE
        std::lock_guard<std::mutex> lock(mutex_);
#endif
        return std::vector<EventType>(queue_.begin(), queue_.end());
    }

    /**
     * @brief Clear all queued events
     *
     * Thread-safe when SCE_THREAD_SAFE is enabled.
     */
    void clear() {
#ifdef SCE_THREAD_SAFE
        std::lock_guard<std::mutex> lock(mutex_);
#endif
        queue_.clear();
    }

    /**
     * @brief Process all internal events with a handler (§scxml-D-mainEventLoop)
     *
     * Takes the events from the front of the queue one at a time and hands
     * each to the handler, until the queue is empty. This implements the
     * macrostep completion logic where all internal events generated during
     * state entry are processed before external events: an event the handler
     * raises is queued behind those already there and handled by the same
     * call (FIFO).
     *
     * The handler runs with no lock held, so it may use this queue (raise,
     * clear, size) and other threads may use it while the handler runs. Each
     * event is taken under the lock, so:
     * - every event is handled once, by one caller, in the order it was taken;
     * - a clear() while the handler runs drops the events not yet taken, and
     *   the call returns once the queue is empty;
     * - callers of processAll on two threads at once share the events between
     *   them, and their handlers may run at the same time.
     *
     * If the handler throws, the event it was given has been taken and the
     * rest stay queued. Its return value is not read.
     *
     * Thread-safe when SCE_THREAD_SAFE is enabled.
     *
     * @param handler Function to process each event: handler(EventType &)
     */
    template <typename Handler> void processAll(Handler handler) {
#ifdef SCE_THREAD_SAFE
        // Held while an event is taken, released while it is handled. A handler
        // that throws leaves it released, which the lock's destructor then
        // leaves alone.
        std::unique_lock<std::mutex> lock(mutex_);
#endif
        while (!queue_.empty()) {
            EventType event = std::move(queue_.front());
            queue_.pop_front();
#ifdef SCE_THREAD_SAFE
            lock.unlock();
#endif
            handler(event);
#ifdef SCE_THREAD_SAFE
            lock.lock();
#endif
        }
    }

private:
    std::deque<EventType> queue_;  // FIFO ordering per §scxml-3.13

#ifdef SCE_THREAD_SAFE
    mutable std::mutex mutex_;  // Mutex for thread-safe operations (mutable for const methods)
#endif
};

}  // namespace SCE::Core

#endif  // SCE_CPP_CORE_EVENT_QUEUE_MANAGER_H
