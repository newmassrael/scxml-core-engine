// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#pragma once

#include "IEventRaiser.h"
#include "SCXMLTypes.h"
#include "core/MacrostepCeilings.h"
#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstdint>
#include <functional>
#include <memory>
#include <mutex>
#include <optional>
#include <queue>
#include <string>
#include <vector>

namespace SCE {

// Forward declarations
class PlatformEventRaiserHelper;
class SynchronousEventRaiserHelper;
class QueuedEventRaiserHelper;
class IEventScheduler;

/**
 * @brief SCXML-compliant asynchronous implementation of IEventRaiser
 *
 * This class implements the SCXML "fire and forget" event model using
 * asynchronous event queues to prevent deadlocks and ensure proper
 * event processing order as specified by W3C SCXML standard.
 *
 * Lock ordering (always acquire in this order to prevent deadlocks):
 *   1. queueMutex_              (async event queue)
 *   2. synchronousQueueMutex_   (SCXML mode synchronous queue)
 *   3. callbackMutex_           (event callback registration)
 *   4. lastProcessedEventMutex_ (debug/snapshot state)
 */
class EventRaiserImpl : public IEventRaiser {
    // Forward declarations for EventScheduler support
    friend class IEventScheduler;

    // Allow PlatformEventRaiserHelper and its implementations to access private members
    friend class PlatformEventRaiserHelper;
    friend class SynchronousEventRaiserHelper;
    friend class QueuedEventRaiserHelper;
    friend std::unique_ptr<PlatformEventRaiserHelper> createPlatformEventRaiserHelper(EventRaiserImpl *,
                                                                                      std::shared_ptr<IEventScheduler>);

public:
    /**
     * @brief How many links an `error.*` chain may have before this raiser
     *        stops feeding it — see `getErrorCascadeEvents()`
     *
     * The number, and why it is that one, is `Core::MAX_ERROR_CASCADE_DEPTH`,
     * shared with the AOT engine. Here it also caps recursion: executable
     * content runs a nested drain, so each link is a stack frame.
     */
    static constexpr uint32_t MAX_ERROR_CASCADE_DEPTH = Core::MAX_ERROR_CASCADE_DEPTH;

    using EventCallback = std::function<bool(const std::string &, const std::string &)>;
    using EventCallbackWithOrigin = std::function<bool(const std::string &, const std::string &, const std::string &)>;

    /**
     * @brief W3C SCXML event priority for queue processing
     */
    enum class EventPriority {
        INTERNAL = 0,  // High priority - internal queue events (raise, send with target="#_internal")
        EXTERNAL = 1   // Low priority - external queue events (send without target or with external targets)
    };

    /**
     * @brief Thread-local event context for §scxml-5.10 metadata passing
     *
     * Consolidates all thread-local variables into a single struct.
     * Set before event callback execution, cleared after callback returns.
     * StateMachine reads this during processEvent() to populate _event fields.
     */
    struct EventContext {
        std::optional<Core::EventOrigin> origin;  // _event.origin and _event.origintype, one pair
        std::string sender;                       // the sending session's id, set by its delivering processor
        std::string sendId;                       // §scxml-5.10: _event.sendid
        std::string invokeId;                     // §scxml-5.10: _event.invokeid
        std::string eventType;                    // §scxml-5.10: "internal"/"platform"/"external"
        std::optional<ScriptValue> typedData;     // Engine-agnostic typed data (avoids JSON round-trip)
        // W3C SCXML Appendix D mainEventLoop: which of the two queues this
        // event was dequeued from. Distinct from `eventType`, which is the
        // 5.10.1 `_event.type` string and reads "platform" for the done and
        // error families whichever queue carried them. Consumers that must
        // act only at the external-dequeue point — autoforward is the one
        // the spec names — key on this, never on the event's name.
        bool isExternalQueue = false;

        void clear() {
            origin.reset();
            sender.clear();
            sendId.clear();
            invokeId.clear();
            eventType.clear();
            typedData.reset();
            isExternalQueue = false;
        }
    };

    /**
     * @brief RAII guard for thread-local EventContext
     * Sets context on construction, clears on destruction (exception-safe).
     */
    struct EventContextGuard {
        explicit EventContextGuard(EventContext ctx) {
            currentEventContext_ = std::move(ctx);
        }

        ~EventContextGuard() {
            currentEventContext_.clear();
        }

        EventContextGuard(const EventContextGuard &) = delete;
        EventContextGuard &operator=(const EventContextGuard &) = delete;
    };

    /**
     * @brief Event descriptor for queued events with W3C SCXML priority support
     */
    struct QueuedEvent {
        std::string eventName;
        std::string eventData;
        std::optional<Core::EventOrigin> origin;  // §scxml-5.10.1: _event.origin and _event.origintype
        std::string sender;                       // the sending session's id (docs/adr/0090), empty for none
        std::string sendId;                       // §scxml-5.10.1: _event.sendid - sendid from send element
        std::string invokeId;  // §scxml-5.10.1: _event.invokeid - invokeid from invoked child process
        std::chrono::steady_clock::time_point timestamp;
        EventPriority priority;
        std::optional<ScriptValue> typedData;  // Engine-agnostic typed data (avoids JSON round-trip)
        /// The order this event was queued in, among events whose timestamps
        /// are equal. A timestamp is not always the moment of queuing — a
        /// delayed send carries the instant it was due — and two events can
        /// share one: two sends due at the same logical instant, or two raises
        /// the clock could not tell apart. A heap leaves equal keys in no
        /// particular order, and §scxml-3.12.1 processes events in the order
        /// they were inserted. Copied with the event, so setting events aside
        /// and putting them back keeps it.
        std::uint64_t sequence;

        QueuedEvent(const std::string &name, const std::string &data, EventPriority prio = EventPriority::INTERNAL,
                    std::optional<Core::EventOrigin> eventOrigin = std::nullopt, std::string senderSessionId = "",
                    const std::string &sid = "", const std::string &iid = "",
                    std::chrono::steady_clock::time_point ts = std::chrono::steady_clock::time_point(),
                    std::optional<ScriptValue> typed = std::nullopt)
            : eventName(name), eventData(data), origin(std::move(eventOrigin)), sender(std::move(senderSessionId)),
              sendId(sid), invokeId(iid),
              timestamp(ts.time_since_epoch().count() > 0 ? ts : std::chrono::steady_clock::now()), priority(prio),
              typedData(std::move(typed)), sequence(nextSequence()) {}

    private:
        static std::uint64_t nextSequence() {
            static std::atomic<std::uint64_t> next{0};
            return next.fetch_add(1, std::memory_order_relaxed);
        }
    };

    /**
     * @brief Comparator for priority queue - orders by priority (INTERNAL first), then timestamp, then the order
     *        of queuing (FIFO)
     * Note: std::priority_queue is a max-heap, so we invert the comparison
     */
    struct QueuedEventComparator {
        bool operator()(const QueuedEvent &a, const QueuedEvent &b) const {
            // Invert comparison for max-heap: we want INTERNAL (0) before EXTERNAL (1)
            if (a.priority != b.priority) {
                return a.priority > b.priority;  // Lower priority value = higher actual priority
            }
            // For same priority, older timestamp should come first (FIFO)
            if (a.timestamp != b.timestamp) {
                return a.timestamp > b.timestamp;  // Older timestamp = lower in heap
            }
            return a.sequence > b.sequence;
        }
    };

    /**
     * @brief Create an EventRaiser with optional callback
     * @param callback Optional event callback function
     */
    explicit EventRaiserImpl(EventCallback callback = nullptr);

    /**
     * @brief Destructor - ensures clean shutdown
     */
    ~EventRaiserImpl();

    /**
     * @brief Set the event callback function
     * @param callback Function to call when events are raised
     */
    void setEventCallback(EventCallback callback);

    /**
     * @brief Clear the event callback
     */
    void clearEventCallback();

    /**
     * @brief The inbox of the machine this raiser serves, as a raise from another
     *        thread reaches it (docs/adr/0084, D8; ARCHITECTURE.md "Engine Threading")
     *
     * The machine's queues are its owner's: the thread running its macrostep. A
     * raise this raiser would put on a queue, made on a thread that is not running
     * the machine while another thread is, is posted to the machine's inbox instead,
     * and the thread running the machine applies it at its next macrostep boundary.
     * A raise the owner makes, or one made while no thread runs the machine, is
     * queued as it always was.
     */
    struct ForeignEntry {
        /// Whether a raise made on the calling thread now is made from another
        /// thread while a macrostep of the machine runs.
        std::function<bool()> isForeignNow;
        /// Post @p event, for the queue it belongs to; whether the inbox took it.
        /// A refusal is the machine's to count: the raise is not queued either way.
        std::function<bool(Core::EventMetadata &&event, EventQueue queue)> post;
        /// Called before a raise this raiser puts on the external queue itself:
        /// the machine applies, when the calling thread runs it, what the inbox
        /// holds, so the external queue takes events in the order they arrived and
        /// a post made before the raise is not overtaken by it.
        std::function<void()> beforeExternalEnqueue;
    };

    /**
     * @brief Install the inbox a raise from another thread is posted to (see
     *        `ForeignEntry`); the machine installs it when it takes this raiser
     */
    void setForeignEntry(ForeignEntry entry);

    /**
     * @brief Remove the inbox installed with `setForeignEntry`: every raise is
     *        queued again, as before a machine took this raiser
     */
    void clearForeignEntry();

    /**
     * @brief Shutdown the async processing (for clean destruction)
     */
    void shutdown() override;

    /**
     * @brief Set EventScheduler for delayed event polling (WASM support)
     *
     * §scxml-6.2: Enable delayed send element support by providing scheduler access.
     * Platform-specific behavior handled by PlatformEventRaiserHelper.
     *
     * @param scheduler Shared pointer to EventScheduler instance
     *
     * Note: Optional - if not set, delayed events won't be polled (WASM will miss delayed events)
     */
    void setScheduler(std::shared_ptr<IEventScheduler> scheduler);

    /**
     * @brief Get EventScheduler for scheduler mode access
     *
     * Enable parent-child scheduler mode inheritance for interactive debugging.
     * Allows parent state machine to propagate MANUAL mode to child invoke sessions.
     *
     * @return Shared pointer to EventScheduler instance, or nullptr if not set
     */
    std::shared_ptr<IEventScheduler> getScheduler() const override;

    /**
     * @brief Cancel all queued events from a specific session (§scxml-6.4.3 compliance)
     *
     * Removes all events in the synchronous queue that originated from the specified session.
     * This is required when cancelling invokes to prevent processing events from cancelled children.
     *
     * @param senderSessionId Session ID whose events should be cancelled, matched
     *        against each queued event's sender (never its origin's address)
     * @return Number of events that were cancelled
     */
    size_t cancelEventsForSession(const std::string &senderSessionId) override;

    /**
     * @brief §scxml-3.12.2: `error.*` events refused because an error handler kept raising them
     *
     * See `IEventRaiser::getErrorCascadeEvents`. This raiser owns the queue the
     * chain feeds, so it is where the chain is counted and cut.
     */
    uint32_t getErrorCascadeEvents() const override;

    /**
     * @brief The most recent event `getErrorCascadeEvents()` refused, empty when none
     */
    std::string getLastErrorCascadeEvent() const override;

    /**
     * @brief §scxml-3.12.2: forget the chain, because the host has called in again
     *
     * See `IEventRaiser::resetErrorCascadeDepth`. The count of what was refused
     * is untouched — that is a fact about the past, not a mode.
     */
    void resetErrorCascadeDepth() override;

    // IEventRaiser interface
    bool raiseEvent(const std::string &eventName, const std::string &eventData) override;
    bool raiseEvent(const std::string &eventName, const std::string &eventData, const std::string &sendId,
                    bool) override;
    bool raiseEvent(const Core::EventMetadata &event) override;
    bool raiseInternalEvent(const std::string &eventName, const std::string &eventData) override;
    bool raiseExternalEvent(const std::string &eventName, const std::string &eventData) override;
    bool raiseExternalEvent(const Core::EventMetadata &event) override;
    bool isReady() const override;
    void setImmediateMode(bool immediate) override;

    /**
     * @brief Check if immediate mode is currently enabled
     * @return true if immediate mode is enabled, false otherwise
     */
    bool isImmediateModeEnabled() const override {
        return immediateMode_.load();
    }

    void processQueuedEvents() override;

    /**
     * @brief W3C SCXML compliance: Process only ONE event from the queue
     * @return true if an event was taken and processed — whether or not a
     *         transition answered it — false if the queue is empty, or another
     *         thread runs the machine and takes the queue itself (docs/adr/0084, D8)
     */
    bool processNextQueuedEvent() override;

    /**
     * @brief Get information about the last processed event (for time-travel debugging)
     *
     * Enable interactive visualizer to track internal events from raise actions.
     * This allows step backward to replay internal events correctly.
     *
     * @param outEventName Output parameter for event name (empty if no event processed yet)
     * @param outEventData Output parameter for event data
     * @return true if last processed event info is available, false otherwise
     */
    bool getLastProcessedEvent(std::string &outEventName, std::string &outEventData) const;

    /**
     * @brief Check if there are queued events waiting to be processed
     * @return true if queue has events, false if empty
     */
    bool hasQueuedEvents() const override;

    /**
     * @brief Check if there are INTERNAL priority events in the queue
     *
     * §scxml-3.13: Used to enforce event priority - EXTERNAL events should not
     * use immediate mode when INTERNAL events are queued, ensuring INTERNAL events
     * are processed first.
     *
     * @return true if queue has INTERNAL priority events, false otherwise
     */
    bool hasQueuedInternalEvents() const override;

    /**
     * @brief Take the head of one of the two queues for the caller to process
     *        — see IEventRaiser::takeQueuedEvent
     */
    std::optional<Core::EventMetadata> takeQueuedEvent(EventQueue queue) override;

    /**
     * @brief Name what `takeQueuedEvent` would take, leaving the queue as it is
     *        — see IEventRaiser::peekQueuedEventName
     */
    std::optional<std::string> peekQueuedEventName(EventQueue queue) override;

    /**
     * @brief Append an event to one of the two queues, never dispatching it —
     *        see IEventRaiser::enqueue
     */
    bool enqueue(const Core::EventMetadata &event, EventQueue queue) override;

    /**
     * @brief Run @p dispatch inside the error-chain scope this raiser's own
     *        dispatches use — see IEventRaiser::dispatchTaken
     */
    bool dispatchTaken(const std::string &eventName, const std::function<bool()> &dispatch) override;

    /**
     * @brief Get snapshot of current event queues for visualization/debugging
     *
     * Retrieves current contents of internal and external event queues
     * for use in interactive visualization and time-travel debugging.
     *
     * @param outInternal Output vector for internal queue events
     * @param outExternal Output vector for external queue events
     */
    void getEventQueues(std::vector<EventSnapshot> &outInternal,
                        std::vector<EventSnapshot> &outExternal) const override;

    /**
     * @brief Clear all queued events (for time-travel debugging reset)
     *
     * W3C SCXML: Removes all events from internal and external queues
     * to allow clean state restoration in interactive visualization.
     */
    void clearQueue();

    /**
     * @brief A delayed send of this session's, as a turn holds it (docs/adr/0172, D3)
     *
     * What `getEventQueues` shows of it, beside the queues, until it is delivered:
     * the event, its id, where it goes, and the moment it came due.
     */
    struct HeldDelivery {
        std::string name;
        std::string data;
        std::string sendId;
        /// Where it goes: empty for this session's own external queue,
        /// `#_internal` for its internal one, the target as the send wrote it
        /// otherwise (`#_parent`, `#_<invokeid>`, a session, a processor).
        std::string target;
        /// The moment it came due, on the clock of the scheduler that released
        /// it, in its microseconds.
        std::chrono::microseconds dueAt{0};
        /// The delivery, done when a turn opens past `dueAt`.
        std::function<void()> deliver;
    };

    /**
     * @brief Hold `held` for a later turn when it came due after the reading of
     *        the turn running now (docs/adr/0172, D3)
     *
     * A generated engine's turn takes from its scheduler only the delayed sends
     * due at the reading the turn opened with, and delivers each to its target
     * then: a send that comes due while the turn runs stays in the scheduler until
     * the next turn. The Interpreter's scheduler releases on threads of its own,
     * so what it releases while a turn of this session runs is handed here, and
     * held when it is due past that turn's reading. Whatever the target: this
     * session's own queues, a parent, a child, a session, a host's processor, a
     * host-run invocation's deadline.
     *
     * @return Whether it was held; when not, the caller delivers it now
     */
    bool holdUntilItsTurn(HeldDelivery held);

    /**
     * @brief A turn of the machine opened at `readingUs`, the one reading of the
     *        clock its delays are counted from, in its microseconds
     *        (docs/adr/0172, D3)
     *
     * From here until `closeTurn`, a release past `readingUs` is held
     * (`holdUntilItsTurn`). The deliveries held before that are due by
     * `readingUs` are taken out and handed back, in the order of their due
     * moments, for the caller to do now, before anything of the turn runs. None
     * for a turn whose clock could not be read, which holds nothing.
     */
    std::vector<std::function<void()>> openTurnAt(std::optional<int64_t> readingUs);

    /// The turn opened by `openTurnAt` has ended.
    void closeTurn();

    /// Whether a delivery held for a later turn is due by `nowUs`: what a machine
    /// that has just ended a turn opens the next one for.
    bool holdsReleasesDueBy(int64_t nowUs) const;

    /**
     * @brief Drop the held delivery of the send `sendId`, for a `<cancel>`
     *
     * A send held for a later turn has not been delivered, so a `<cancel>` the
     * turn runs reaches it, as it reaches one still waiting in the scheduler.
     *
     * @return Whether one was dropped
     */
    bool cancelHeld(const std::string &sendId);

    /**
     * @brief Internal method to raise event with specific priority (for W3C SCXML compliance)
     * @param event The event with every field its processor wrote: name, data, sendid,
     *        invokeid, the origin pair and the sender (docs/adr/0090), and typed data.
     *        Its `type` is not read: `_event.type` is decided by the queue it is taken from.
     * @param priority Event priority (INTERNAL or EXTERNAL)
     * @param timestampNs The instant a restored or delayed event was due, 0 for now
     * @return true if the event was successfully queued, false if the raiser is not ready
     */
    bool raiseEventWithPriority(Core::EventMetadata event, EventPriority priority, int64_t timestampNs = 0);

private:
    /**
     * @brief Background worker thread for processing events
     */
    void eventProcessingWorker();

    /**
     * @brief Process a single event from the queue
     */
    void processEvent(const QueuedEvent &event);

    /**
     * @brief Execute callback for a queued event (synchronous processing)
     *
     * §scxml-3.13: Event processing result indicates whether state transition occurred.
     * The return value reflects the callback's transition success, not just execution status.
     *
     * @param event Event to process
     * @return true if event caused successful state transition, false otherwise
     */
    bool executeEventCallback(const QueuedEvent &event);

    /**
     * @brief Look at, or take, the head of one of the two queues
     *
     * The one place that knows the external queue's head is not the structure's
     * head. `takeQueuedEvent` and `peekQueuedEventName` differ only in what they
     * do with it, so both hand that to @p visit and the walk past the INTERNAL
     * events queued above it is written once.
     *
     * @param visit Called under the queue's lock, with the queue, whether the wanted
     *              queue has a head, and whether it is the external one; returns what
     *              this call returns
     */
    template <typename Visit> auto overTheHeadOf(EventQueue queue, Visit &&visit);

    /// The inbox installed with `setForeignEntry`, or none.
    std::shared_ptr<const ForeignEntry> installedForeignEntry() const;

    /**
     * @brief Whether another thread runs the machine @p entry belongs to now
     *        (`ForeignEntry::isForeignNow`); false when no machine installed one
     */
    static bool runByAnotherThread(const std::shared_ptr<const ForeignEntry> &entry);

    /**
     * @brief Post a raise this raiser was about to queue to its machine's inbox,
     *        when it is made from another thread while the machine runs
     *        (`ForeignEntry`)
     *
     * @return The inbox's answer when the raise was posted, or std::nullopt when it
     *         is to be queued here
     */
    std::optional<bool> postFromAnotherThread(const Core::EventMetadata &event, EventPriority priority);

    /**
     * @brief Have the machine apply what its inbox holds before this raiser puts
     *        an event on the external queue (`ForeignEntry::beforeExternalEnqueue`)
     */
    void applyHeldBeforeExternalEnqueue();

    // Event callback
    EventCallback eventCallback_;

    // docs/adr/0084, D8: the inbox a raise from another thread is posted to. Read
    // and replaced under callbackMutex_, and held by a pointer so a raise copies
    // one reference, not the functions.
    std::shared_ptr<const ForeignEntry> foreignEntry_;

    // §scxml-5.10: Consolidated thread-local event context for callback execution
    static thread_local EventContext currentEventContext_;

public:
    /**
     * @brief Get the current thread-local event context
     * Set during event callback execution, contains all §scxml-5.10 event metadata.
     * StateMachine reads this during processEvent() to populate _event fields.
     */
    static const EventContext &getCurrentEventContext() {
        return currentEventContext_;
    }

    // Convenience accessors (delegate to EventContext)
    static const std::optional<Core::EventOrigin> &getCurrentOrigin() {
        return currentEventContext_.origin;
    }

    static const std::string &getCurrentSender() {
        return currentEventContext_.sender;
    }

    static const std::string &getCurrentSendId() {
        return currentEventContext_.sendId;
    }

    static const std::string &getCurrentInvokeId() {
        return currentEventContext_.invokeId;
    }

    static const std::string &getCurrentEventType() {
        return currentEventContext_.eventType;
    }

    /**
     * @brief Whether the event being dispatched came off the external queue
     *
     * W3C SCXML Appendix D mainEventLoop performs autoforward and
     * `<finalize>` at one point only: after `externalQueue.dequeue()`.
     * Internal-queue events never reach that point, which is what keeps
     * `error.*` and `done.state.*` out of the forwarded set — the exclusion
     * is the queue they were raised onto, not how their names are spelled.
     */
    static bool isCurrentEventFromExternalQueue() {
        return currentEventContext_.isExternalQueue;
    }

    static const std::optional<ScriptValue> &getCurrentTypedData() {
        return currentEventContext_.typedData;
    }

    mutable std::mutex callbackMutex_;

    // Platform-specific event processing helper (Zero Duplication Principle)
    std::unique_ptr<PlatformEventRaiserHelper> platformHelper_;

    // §scxml-6.2: EventScheduler for delayed event polling (WASM support)
    std::shared_ptr<IEventScheduler> scheduler_;

    // Asynchronous processing infrastructure
    std::queue<QueuedEvent> eventQueue_;
    std::mutex queueMutex_;
    std::condition_variable queueCondition_;
    std::atomic<bool> shutdownRequested_;
    std::atomic<bool> isRunning_;

    // SCXML compliance mode and synchronous queue
    std::atomic<bool> immediateMode_;
    std::priority_queue<QueuedEvent, std::vector<QueuedEvent>, QueuedEventComparator> synchronousQueue_;
    mutable std::mutex synchronousQueueMutex_;

    /// docs/adr/0172, D3: the deliveries held for a later turn, in the order
    /// released (`holdUntilItsTurn`), and the reading of the turn running now,
    /// none between turns. Both guarded by `synchronousQueueMutex_`.
    std::vector<HeldDelivery> heldDeliveries_;
    std::optional<int64_t> turnReadingUs_;

    // Time-travel debugging support - track last processed event
    std::string lastProcessedEventName_;
    std::string lastProcessedEventData_;
    mutable std::mutex lastProcessedEventMutex_;

    // §scxml-3.12.2: this raiser is dispatching an `error.*` event, which is
    // the state in which a newly raised error is a link in a chain rather than
    // a first failure; how long that chain is; and what was refused because of
    // it. See `getErrorCascadeEvents()`.
    //
    // Dispatch here is re-entrant — executable content runs a nested drain —
    // so the flag is saved and restored around each dispatch rather than
    // cleared, and every field is atomic because the async worker thread
    // dispatches through the same path.
    std::atomic<bool> handlingErrorEvent_{false};
    // How many dispatches are on the stack. The five queue-draining engines
    // end a chain when the internal queue empties; this raiser has no such
    // moment — executable content dispatches into it again — so the equivalent
    // is the OUTERMOST dispatch returning, which is what this counts.
    std::atomic<uint32_t> dispatchDepth_{0};
    std::atomic<uint32_t> errorCascadeDepth_{0};
    std::atomic<uint32_t> errorCascadeEvents_{0};
    std::string lastErrorCascadeEvent_;
    mutable std::mutex lastErrorCascadeEventMutex_;

    /**
     * @brief Marks one dispatch as "an error handler is running" for the raise
     *        path to read, and ends the chain when the dispatch is anything else
     *
     * Restores the previous value rather than clearing it: a transition's
     * executable content dispatches through this raiser again, so the scopes
     * nest, and clearing would tell the inner frame's raise that it is a first
     * failure.
     */
    struct ErrorChainScope {
        ErrorChainScope(EventRaiserImpl &raiser, const std::string &eventName);
        ~ErrorChainScope();

        ErrorChainScope(const ErrorChainScope &) = delete;
        ErrorChainScope &operator=(const ErrorChainScope &) = delete;

    private:
        EventRaiserImpl &raiser_;
        bool previous_;
    };
};

}  // namespace SCE