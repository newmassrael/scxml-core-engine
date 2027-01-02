// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// This file is part of SCE (SCXML Core Engine).
//
// Dual Licensed:
// 1. AGPL-3.0 + Linking Exception: Free for unmodified use (see LICENSE-EXCEPTION.md)
// 2. Commercial: For modifications (contact newmassrael@gmail.com)
//
// Commercial License:
//   Pricing: contact newmassrael@gmail.com
//   Contact: https://github.com/newmassrael
//
// Full terms: https://github.com/newmassrael/scxml-core-engine/blob/main/LICENSE

#ifndef SCE_CPP_COMMON_SEND_SCHEDULING_HELPER_H
#define SCE_CPP_COMMON_SEND_SCHEDULING_HELPER_H

#include "common/StringUtils.h"

#include <atomic>
#include <chrono>
#include <cstdint>
#include <limits>
#include <map>
#include <memory>
#include <optional>
#include <regex>
#include <string>
#include <unordered_map>
#include <utility>

namespace SCE {

/**
 * @brief What a `<send>` addressed to a host-served processor said
 *
 * Forward-declared rather than included: `core/HostProcessor.h` is above this
 * header in the dependency order, and a scheduled entry only ever stores,
 * copies and hands back a `shared_ptr` to one. The pointer is created where the
 * type is complete (`StaticExecutionEngine::scheduleHostSend`), which is where
 * `shared_ptr` captures its deleter, so an incomplete type here is well-formed.
 */
struct HostSendRequest;

/**
 * @brief Which start of which host-run invocation a scheduled deadline ends
 *
 * Forward-declared for the reason HostSendRequest is. The queue indexes a
 * deadline by the token it is handed beside the pointer, so it never needs the
 * complete type.
 */
struct HostInvokeDeadline;

/**
 * @brief §scxml-6.2: where a delayed `<send>`'s event goes when it comes due
 *
 * A `delay` postpones a send; it does not change where the send goes. The
 * target is resolved when the send is made, and this records the answer so
 * the delivery at the end of the delay reaches it. An entry without one goes
 * to the sending session's own external queue — a send with no target, or one
 * naming this session.
 *
 * `eventName` is the event as the receiving machine resolves it: a child or a
 * parent is another machine with its own event set, so the name is what
 * crosses, as it does on an immediate send. For this session's own queues it
 * is the name the event was sent under, which is `_event.name` there when the
 * member is not called that (§scxml-5.10).
 */
struct ScheduledRoute {
    enum class Kind {
        /// This session's own external queue, for an event sent under a name
        /// that is not its member's own: a `<send eventexpr>` computes the name
        /// (§scxml-3.12.1), so the entry carries it in `eventName`. An event
        /// sent under its own name takes no route.
        ExternalQueue,
        InternalQueue,  ///< `#_internal`: this session's internal queue
        Invocation,     ///< `#_<invokeid>`: an invocation of this session
        Parent,         ///< `#_parent`: the session that invoked this one
        Session,        ///< a session named by its id — a child's published location (§scxml-C-1)
        MeshPeer,       ///< `#<peer>`: a Mesh peer (SCE_MESH.md §mesh-9.5)
    };

    /// Only a Kind::MeshPeer route carries `meshInvokeId`, so every other
    /// route is written with the three fields it has.
    explicit ScheduledRoute(Kind routeKind, std::string routeEventName = {}, std::string routeAddress = {},
                            std::string routeMeshInvokeId = {})
        : kind(routeKind), eventName(std::move(routeEventName)), address(std::move(routeAddress)),
          meshInvokeId(std::move(routeMeshInvokeId)) {}

    Kind kind;
    std::string eventName;
    /// The invoke id (Kind::Invocation), the session id (Kind::Session), or
    /// the `#<peer>` target or Mesh session endpoint (Kind::MeshPeer;
    /// common/MeshEndpoint.h).
    std::string address;
    /// SCE_MESH.md §mesh-10.7: for Kind::MeshPeer, the invokeid of the event
    /// being processed when the send was MADE. Captured then because a reply
    /// answers the request that was current at the send; at the deadline the
    /// current event is whatever arrived in between.
    std::string meshInvokeId;
};

/**
 * @brief Helper for W3C SCXML <send> delay parsing
 *
 * Single Source of Truth for delay parsing logic shared between:
 * - Interpreter engine (EventSchedulerImpl)
 * - AOT engine (StaticExecutionEngine)
 *
 * W3C SCXML References:
 * - 6.2: Send element delay/delayexpr semantics
 */
class SendSchedulingHelper {
public:
    /**
     * @brief A `<send>` delay, read as the CSS2 time §scxml-6.2 names
     *
     * The grammar is ARCHITECTURE.md's "Durations (Single Source of Truth)":
     * surrounding ASCII whitespace aside, a non-negative number (digits with
     * an optional fraction of at least one digit, or a leading '.' and digits;
     * no sign, no exponent) followed directly by "ms" or "s", either case. The
     * microseconds are computed in exact decimal, never through a double, and
     * never exceed INT64_MAX: a delay is held at the precision its text
     * states, and a digit past the microsecond that is not zero rounds it up
     * to the next one, since a delayed event is delivered no earlier than its
     * delay. tests/durations/css2_time.json holds the cases every engine is
     * measured against.
     *
     * @return the delay, or std::nullopt when the text is not a time — a bare
     *         number included — so the caller raises the argument error rather
     *         than choosing a wait
     */
    static std::optional<std::chrono::microseconds> parseDelayString(const std::string &delayStr) {
        const auto isSpace = [](char c) {
            return (c == ' ') || (c == '\t') || (c == '\n') || (c == '\r') || (c == '\f') || (c == '\v');
        };
        size_t begin = 0;
        size_t end = delayStr.size();
        while ((begin < end) && isSpace(delayStr[begin])) {
            ++begin;
        }
        while ((end > begin) && isSpace(delayStr[end - 1U])) {
            --end;
        }
        int64_t scale = 0;
        if (((end - begin) >= 2U) && (lowerAscii(delayStr[end - 2U]) == 'm') &&
            (lowerAscii(delayStr[end - 1U]) == 's')) {
            scale = 1000;
            end -= 2;
        } else if (((end - begin) >= 1U) && (lowerAscii(delayStr[end - 1U]) == 's')) {
            scale = 1000000;
            end -= 1;
        } else {
            return std::nullopt;
        }
        const size_t point = delayStr.find('.', begin);
        const size_t wholeEnd = ((point != std::string::npos) && (point < end)) ? point : end;
        const bool hasFraction = wholeEnd < end;
        const auto allDigits = [&delayStr](size_t from, size_t to) {
            for (size_t i = from; i < to; ++i) {
                if (!isAsciiDigit(delayStr[i])) {
                    return false;
                }
            }
            return true;
        };
        // A number is digits, digits "." digits, or "." digits: the fraction
        // is never empty, and there is at least one digit somewhere.
        if (!allDigits(begin, wholeEnd) ||
            (hasFraction && (((wholeEnd + 1U) == end) || !allDigits(wholeEnd + 1U, end)))) {
            return std::nullopt;
        }
        if ((wholeEnd == begin) && !hasFraction) {
            return std::nullopt;
        }
        constexpr int64_t kMax = std::numeric_limits<int64_t>::max();
        int64_t us = 0;
        for (size_t i = begin; i < wholeEnd; ++i) {
            const auto digit = static_cast<int64_t>(codeUnitOf(delayStr[i]) - codeUnitOf('0'));
            if (us > ((kMax - digit) / 10)) {
                return std::nullopt;
            }
            us = (us * 10) + digit;
        }
        if (us > (kMax / scale)) {
            return std::nullopt;
        }
        us *= scale;
        // The fraction digits that name whole microseconds count; any other
        // that is not zero leaves a part of one, which rounds the delay up.
        int64_t place = scale / 10;
        bool part = false;
        // With no fraction `wholeEnd` is `end`, so the loop has nothing to read.
        for (size_t i = wholeEnd + 1U; i < end; ++i) {
            if (place == 0) {
                part = part || (delayStr[i] != '0');
                continue;
            }
            const int64_t add = static_cast<int64_t>(codeUnitOf(delayStr[i]) - codeUnitOf('0')) * place;
            if (us > (kMax - add)) {
                return std::nullopt;
            }
            us += add;
            place /= 10;
        }
        if (part) {
            if (us == kMax) {
                return std::nullopt;
            }
            ++us;
        }
        return std::chrono::microseconds{us};
    }

    /**
     * @brief The moment of an engine's clock a delay comes due at
     *
     * Every scheduler of the C++ engines counts microseconds, what
     * parseDelayString holds a delay in, so the deadline is the delay's own
     * count after the reading and no rounding stands between them: a delay of
     * 0.3ms is due 300 microseconds on (docs/adr/0134). §scxml-6.2 delivers a
     * delayed event no earlier than its delay, so the deadline is held at the
     * clock's largest count rather than wrapped into the past. A negative
     * delay is none.
     */
    static uint64_t deadlineUs(uint64_t nowUs, std::chrono::microseconds delay) {
        const uint64_t wait = (delay.count() > 0) ? static_cast<uint64_t>(delay.count()) : 0U;
        return (wait > (UINT64_MAX - nowUs)) ? UINT64_MAX : (nowUs + wait);
    }

    /**
     * @brief The whole milliseconds a wait lasts, rounded up
     *
     * What a host that sleeps in milliseconds is told, and what a wall clock
     * read in them saves: the next whole one, so neither wakes nor restores
     * earlier than the deadline.
     */
    static std::chrono::milliseconds wholeMsCeil(std::chrono::microseconds wait) {
        return std::chrono::ceil<std::chrono::milliseconds>(wait);
    }

    /**
     * @brief The delay a count of milliseconds is, in microseconds
     *
     * For a wait a caller holds as a count of milliseconds: a thousand
     * microseconds each, held at the duration's largest count rather than
     * wrapped into a wait of none.
     */
    static std::chrono::microseconds microsOfMs(uint64_t ms) {
        const uint64_t most = static_cast<uint64_t>(std::chrono::microseconds::max().count());
        return std::chrono::microseconds(
            static_cast<std::chrono::microseconds::rep>((ms > (most / 1000U)) ? most : (ms * 1000U)));
    }
};

/**
 * @brief Core event queue using std::map for W3C SCXML compliant scheduling
 *
 * Single Source of Truth (Zero Duplication) for event scheduling logic:
 * - Interpreter engine (EventSchedulerImpl): Same pattern with thread-safety wrapper
 * - AOT engine (PullScheduler): Direct delegation to this class
 *
 * Design Rationale - Why std::map over std::priority_queue:
 * - §scxml-6.3 requires actual event cancellation, not lazy marking
 * - std::map supports O(log n) deletion by iterator
 * - std::priority_queue does NOT support deletion (only lazy cancellation workaround)
 *
 * Performance:
 * - Insert: O(log n)
 * - Get next (begin): O(1)
 * - Pop (erase begin): O(log n) amortized
 * - Cancel by sendId: O(log n) - ACTUAL removal, not lazy!
 *
 * Thread-safety: NOT thread-safe (caller must provide synchronization)
 *
 * @tparam EventType The event type (enum for AOT, EventDescriptor for Interpreter)
 * @tparam EventDataType Additional data (std::string for AOT, shared_ptr<IEventTarget> for Interpreter)
 */
template <typename EventType, typename EventDataType = std::string> class SchedulerQueueCore {
public:
    /**
     * @brief Microseconds on the engine's `ISceClock`
     *
     * Not a `steady_clock::time_point`: the queue must not know which clock the
     * engine reads, or it would be reading one of its own and the host could
     * not own time. Every method below is handed the reading instead of taking
     * one.
     */
    using TimePoint = uint64_t;

    /**
     * @brief Scheduled event entry
     */
    struct ScheduledEntry {
        EventType event;
        TimePoint fireTime;
        std::string sendId;
        EventDataType eventData;
        uint64_t sequenceNum;  // FIFO ordering for same fireTime
        /**
         * @brief §scxml-6.2.5: the host-served send this entry performs instead
         *        of raising `event`, or null for an ordinary delayed send
         *
         * §scxml-6.2.4 makes a `delay` a property of the SEND and not of the
         * processor it named, so a host-served send with a delay is an ordinary
         * delayed send whose delivery happens to be somebody else's. Keeping it
         * in THIS queue is what makes that true in practice: one deadline order
         * across both kinds, one `<cancel sendid>` path, one `nextFireTime()`.
         * A parallel list would oblige every present and future query to
         * remember it existed — and the one this engine already keeps for
         * delayed HTTP sends is exactly that shape.
         *
         * A pointer, not a value: the request is several strings and a map, and
         * the Interpreter's entries (which never carry one) would otherwise pay
         * its size on every scheduled event.
         */
        std::shared_ptr<const HostSendRequest> hostSend;
        /**
         * @brief The deadline of one start of a host-run invocation, judged when
         *        this entry comes due, or null
         *
         * In this queue for the reason `hostSend` is: one deadline order, one
         * `nextFireTime()`. It has no send id — a deadline is the engine's, not
         * the document's, so no `<cancel>` can name it — and leaves by firing or
         * through `dropHostInvokeDeadline()`.
         */
        std::shared_ptr<const HostInvokeDeadline> hostInvokeDeadline;
        /// The start token `hostInvokeDeadline` belongs to, kept beside it so
        /// the queue can index it without the complete type.
        uint64_t hostInvokeDeadlineToken = 0;
        /**
         * @brief The id of the sending session, whose published location is
         *        `_event.origin` when the event arrives
         *
         * A delayed send is the same event as an immediate one, only later, so
         * waiting must not cost it the address a reply goes back to. The engine
         * writes the SCXML processor's pair from it when it delivers the event
         * (docs/adr/0090). Empty for an engine that carries origin some other
         * way (the Interpreter's target object) and for entries that are not an
         * event.
         */
        std::string sender;
        /**
         * @brief §scxml-6.2: the target a delayed send resolved when it was
         *        made, or null for this session's own external queue
         */
        std::shared_ptr<const ScheduledRoute> route;

        ScheduledEntry(EventType evt, TimePoint fire, std::string id, EventDataType data, uint64_t seq,
                       std::shared_ptr<const HostSendRequest> host = nullptr,
                       std::shared_ptr<const HostInvokeDeadline> deadline = nullptr, uint64_t deadlineToken = 0)
            : event(std::move(evt)), fireTime(fire), sendId(std::move(id)), eventData(std::move(data)),
              sequenceNum(seq), hostSend(std::move(host)), hostInvokeDeadline(std::move(deadline)),
              hostInvokeDeadlineToken(deadlineToken) {}
    };

    using EntryPtr = std::shared_ptr<ScheduledEntry>;

    /**
     * @brief Key for map ordering (fireTime, sequenceNum)
     */
    struct OrderKey {
        TimePoint fireTime;
        uint64_t sequenceNum;

        bool operator<(const OrderKey &other) const {
            if (fireTime != other.fireTime) {
                return fireTime < other.fireTime;
            }
            return sequenceNum < other.sequenceNum;
        }
    };

    /**
     * @brief Schedule an event for future delivery
     *
     * §scxml-6.2: Delayed send
     * §scxml-6.3: If sendId exists, REMOVES old event (not lazy marking!)
     *
     * @param event Event to schedule
     * @param fireTime When the event should fire
     * @param sendId Unique identifier for cancellation
     * @param eventData Additional event data
     * @param hostSend The host-served send this entry performs, or null
     * @param senderSessionId The sending session's id (§scxml-C-1), or empty
     * @param route Where the event goes when due (§scxml-6.2), or null for
     *              this session's own external queue
     * @return The sendId assigned
     */
    std::string schedule(EventType event, TimePoint fireTime, const std::string &sendId,
                         EventDataType eventData = EventDataType{},
                         std::shared_ptr<const HostSendRequest> hostSend = nullptr, std::string senderSessionId = {},
                         std::shared_ptr<const ScheduledRoute> route = nullptr) {
        std::string actualSendId = sendId.empty() ? generateUniqueSendId() : sendId;
        // An id the parser numbered (`__send_<n>`, docs/adr/0045) names an element, not a
        // send, so no author can `<cancel>` it and two waiting sends of one element share
        // it: neither replaces the other nor is found by it.
        const bool addressable = !isElementId(actualSendId);

        // §scxml-6.3: Cancel existing event with same sendId (ACTUAL removal)
        if (addressable) {
            cancel(actualSendId);
        }

        // Create and insert new entry
        uint64_t seqNum = sequenceCounter_++;
        auto entry = std::make_shared<ScheduledEntry>(std::move(event), fireTime, actualSendId, std::move(eventData),
                                                      seqNum, std::move(hostSend));
        entry->sender = std::move(senderSessionId);
        entry->route = std::move(route);

        OrderKey key{fireTime, seqNum};
        auto it = queue_.emplace(key, entry);
        if (addressable) {
            sendIdIndex_[actualSendId] = it.first;
        }

        return actualSendId;
    }

    /// Whether `sendId` is one the parser numbered for a `<send>` that names none
    /// (`__send_<n>`): the id of the element, the same text on every backend, which a saved
    /// state writes for a waiting send.
    static bool isElementId(const std::string &sendId) {
        return sendId.rfind("__send_", 0) == 0;
    }

    /**
     * @brief Arm the deadline of host-run invocation start `deadline.token`
     *
     * Kept out of `sendIdIndex_`: `schedule()` would give it an `auto_<n>` id,
     * and a `<cancel sendidexpr>` that happened to evaluate to that string would
     * then reach a deadline that belongs to the engine. Indexed by token instead,
     * which only `dropHostInvokeDeadline()` asks by.
     */
    void scheduleHostInvokeDeadline(TimePoint fireTime, uint64_t token,
                                    std::shared_ptr<const HostInvokeDeadline> deadline) {
        uint64_t seqNum = sequenceCounter_++;
        auto entry = std::make_shared<ScheduledEntry>(EventType{}, fireTime, std::string{}, EventDataType{}, seqNum,
                                                      nullptr, std::move(deadline), token);
        auto it = queue_.emplace(OrderKey{fireTime, seqNum}, entry);
        deadlineIndex_[token] = it.first;
    }

    /**
     * @brief Drop the pending deadline of host-run start `token`, whose
     *        invocation ended another way — completed or cancelled
     *
     * Leaving it would keep a host ticking toward a deadline that can no longer
     * do anything.
     */
    void dropHostInvokeDeadline(uint64_t token) {
        auto indexIt = deadlineIndex_.find(token);
        if (indexIt == deadlineIndex_.end()) {
            return;
        }
        // Each erase answers what follows the entry, which nothing here reads.
        static_cast<void>(queue_.erase(indexIt->second));
        static_cast<void>(deadlineIndex_.erase(indexIt));
    }

    /**
     * @brief When the pending deadline of host-run start `token` comes due, or
     *        `std::nullopt` when none is pending
     *
     * What a save writes of a running invocation's deadline: one that fired or
     * was dropped is no longer pending, and is not written.
     */
    std::optional<TimePoint> hostInvokeDeadlineDueAt(uint64_t token) const {
        const auto indexIt = deadlineIndex_.find(token);
        if (indexIt == deadlineIndex_.end()) {
            return std::nullopt;
        }
        return indexIt->second->first.fireTime;
    }

    /**
     * @brief Cancel a scheduled event by sendId
     *
     * §scxml-6.3: ACTUALLY REMOVES the event (not lazy marking!)
     *
     * @param sendId The sendId to cancel
     * @return true if found and removed
     */
    bool cancel(const std::string &sendId) {
        if (sendId.empty()) {
            return false;
        }

        auto indexIt = sendIdIndex_.find(sendId);
        if (indexIt == sendIdIndex_.end()) {
            return false;
        }

        queue_.erase(indexIt->second);  // ACTUAL removal!
        sendIdIndex_.erase(indexIt);
        return true;
    }

    /**
     * @brief Check if any events are ready at the given reading
     */
    bool hasReadyEvents(TimePoint now) const {
        return !queue_.empty() && queue_.begin()->first.fireTime <= now;
    }

    /**
     * @brief Pop the next event due at the given reading
     */
    bool popReadyEvent(TimePoint now, EventType &outEvent, EventDataType &outEventData) {
        std::string sendId;
        return popReadyEventImpl(now, outEvent, outEventData, sendId);
    }

    /**
     * @brief Pop the next event due at the given reading (with sendId output)
     */
    bool popReadyEvent(TimePoint now, EventType &outEvent, EventDataType &outEventData, std::string &outSendId) {
        return popReadyEventImpl(now, outEvent, outEventData, outSendId);
    }

    /**
     * @brief Pop the next event due, with its sendId and the sending session
     *        (§scxml-C-1) it was scheduled with
     */
    bool popReadyEvent(TimePoint now, EventType &outEvent, EventDataType &outEventData, std::string &outSendId,
                       std::string &outSender) {
        return popReadyEventImpl(now, outEvent, outEventData, outSendId, nullptr, nullptr, &outSender);
    }

    /**
     * @brief Pop the act due first — an event to raise, or a host-served send
     *        to perform (§scxml-6.2.4 + §scxml-6.2.5)
     *
     * The form a tick loop uses once a queue can hold both. `outHostSend` is
     * null for an ordinary delayed send, in which case `outEvent` /
     * `outEventData` are what to raise; when it is non-null the entry IS the
     * act and the event fields carry nothing meaningful. Deadline order is the
     * queue's, so the two kinds interleave by when the document said they were
     * due and by nothing else.
     */
    bool popReadyAct(TimePoint now, EventType &outEvent, EventDataType &outEventData, std::string &outSendId,
                     std::shared_ptr<const HostSendRequest> &outHostSend) {
        return popReadyEventImpl(now, outEvent, outEventData, outSendId, &outHostSend);
    }

    /**
     * @brief popReadyAct, with a host-run invocation's deadline as a third
     *        kind of act: when `outDeadline` is non-null the entry is that
     *        deadline and the other fields carry nothing meaningful
     */
    bool popReadyAct(TimePoint now, EventType &outEvent, EventDataType &outEventData, std::string &outSendId,
                     std::shared_ptr<const HostSendRequest> &outHostSend,
                     std::shared_ptr<const HostInvokeDeadline> &outDeadline) {
        return popReadyEventImpl(now, outEvent, outEventData, outSendId, &outHostSend, &outDeadline);
    }

    /**
     * @brief popReadyAct, with the sending session (§scxml-C-1) the entry was
     *        scheduled with
     */
    bool popReadyAct(TimePoint now, EventType &outEvent, EventDataType &outEventData, std::string &outSendId,
                     std::string &outSender, std::shared_ptr<const HostSendRequest> &outHostSend,
                     std::shared_ptr<const HostInvokeDeadline> &outDeadline) {
        return popReadyEventImpl(now, outEvent, outEventData, outSendId, &outHostSend, &outDeadline, &outSender);
    }

    /**
     * @brief popReadyAct, with the target a delayed send resolved when it was
     *        made (§scxml-6.2) — null for this session's own external queue
     */
    bool popReadyAct(TimePoint now, EventType &outEvent, EventDataType &outEventData, std::string &outSendId,
                     std::string &outSender, std::shared_ptr<const HostSendRequest> &outHostSend,
                     std::shared_ptr<const HostInvokeDeadline> &outDeadline,
                     std::shared_ptr<const ScheduledRoute> &outRoute) {
        return popReadyEventImpl(now, outEvent, outEventData, outSendId, &outHostSend, &outDeadline, &outSender,
                                 &outRoute);
    }

    bool hasPendingEvents() const {
        return !queue_.empty();
    }

    /**
     * @brief The entry `popReadyAct` would take next, left where it is
     *
     * `fireTime` is the instant it came due. `ownEvent` points at the event it
     * delivers to this machine's own queues, and is null for an entry that
     * delivers none — a host-served send, a host-run invocation's deadline, or a
     * send routed to a child or a parent, whose event is a name the other machine
     * resolves. The pointer is valid until the queue next changes.
     *
     * The same-instant bound reads it before popping: an entry due AT the
     * reading is the only kind a handler can arm during the tick that pops it,
     * and a cut reports the event it was still popping (ARCHITECTURE.md
     * "External-Event Budget"). `std::nullopt` when nothing is ready.
     */
    struct ReadyHead {
        TimePoint fireTime;
        const EventType *ownEvent;
    };

    std::optional<ReadyHead> peekReady(TimePoint now) const {
        if (queue_.empty()) {
            return std::nullopt;
        }
        const ScheduledEntry &entry = *queue_.begin()->second;
        if (entry.fireTime > now) {
            return std::nullopt;
        }
        const bool ownsEvent = !entry.hostSend && !entry.hostInvokeDeadline &&
                               (!entry.route || entry.route->kind == ScheduledRoute::Kind::InternalQueue ||
                                entry.route->kind == ScheduledRoute::Kind::ExternalQueue);
        return ReadyHead{entry.fireTime, ownsEvent ? &entry.event : nullptr};
    }

    /**
     * @brief When the earliest still-queued entry comes due
     *
     * `std::nullopt` when nothing is scheduled. The queue is ordered by
     * (fireTime, sequence), so this is its front — the answer has always been
     * here and nothing could ask for it. A host deciding when to call `tick()`
     * again had to guess an interval instead; see
     * `StaticExecutionEngine::timeUntilNextScheduled()` for what the guess
     * costs.
     */
    std::optional<TimePoint> nextFireTime() const {
        if (queue_.empty()) {
            return std::nullopt;
        }
        return queue_.begin()->first.fireTime;
    }

    size_t size() const {
        return queue_.size();
    }

    /**
     * @brief Every entry still queued, in the order the queue would deliver them
     *
     * By fire time, and by the order they were scheduled in among those due at the
     * same moment: what a save writes (docs/adr/0045). Copies, so the queue is
     * left as it is.
     */
    std::vector<ScheduledEntry> pending() const {
        std::vector<ScheduledEntry> entries;
        entries.reserve(queue_.size());
        for (const auto &[key, entry] : queue_) {
            entries.push_back(*entry);
        }
        return entries;
    }

    void clear() {
        queue_.clear();
        sendIdIndex_.clear();
        deadlineIndex_.clear();
    }

    bool hasEvent(const std::string &sendId) const {
        return sendIdIndex_.count(sendId) > 0;
    }

    TimePoint getNextFireTime() const {
        return queue_.empty() ? std::numeric_limits<TimePoint>::max() : queue_.begin()->first.fireTime;
    }

private:
    bool popReadyEventImpl(TimePoint now, EventType &outEvent, EventDataType &outEventData, std::string &outSendId,
                           std::shared_ptr<const HostSendRequest> *outHostSend = nullptr,
                           std::shared_ptr<const HostInvokeDeadline> *outDeadline = nullptr,
                           std::string *outSender = nullptr,
                           std::shared_ptr<const ScheduledRoute> *outRoute = nullptr) {
        if (queue_.empty() || queue_.begin()->first.fireTime > now) {
            return false;
        }

        auto it = queue_.begin();
        outEvent = std::move(it->second->event);
        outEventData = std::move(it->second->eventData);
        outSendId = it->second->sendId;
        if (outSender != nullptr) {
            *outSender = std::move(it->second->sender);
        }
        if (outRoute != nullptr) {
            *outRoute = std::move(it->second->route);
        }
        if (outHostSend != nullptr) {
            *outHostSend = std::move(it->second->hostSend);
        }
        if (it->second->hostInvokeDeadline) {
            deadlineIndex_.erase(it->second->hostInvokeDeadlineToken);
            if (outDeadline != nullptr) {
                *outDeadline = std::move(it->second->hostInvokeDeadline);
            }
        } else {
            sendIdIndex_.erase(it->second->sendId);
        }
        queue_.erase(it);
        return true;
    }

    static std::string generateUniqueSendId() {
        static std::atomic<uint64_t> counter{0};
        return "auto_" + std::to_string(++counter);
    }

    std::map<OrderKey, EntryPtr> queue_;
    std::unordered_map<std::string, typename std::map<OrderKey, EntryPtr>::iterator> sendIdIndex_;
    // Host-run invocation deadlines by start token; see scheduleHostInvokeDeadline().
    std::unordered_map<uint64_t, typename std::map<OrderKey, EntryPtr>::iterator> deadlineIndex_;
    uint64_t sequenceCounter_ = 0;
};

/**
 * @brief Pull-based event scheduler for AOT-generated state machines
 *
 * Lightweight wrapper around SchedulerQueueCore.
 * Zero Duplication: All scheduling logic in SchedulerQueueCore.
 *
 * Design: Pull-based (caller pulls ready events) vs Push-based (EventSchedulerImpl)
 * Thread-safety: Not thread-safe (AOT state machines are single-threaded)
 */
template <typename EventType> class PullScheduler {
public:
    /**
     * @brief Queue an event to come due at `fireTimeUs` on the engine's clock
     *
     * The deadline is resolved by the caller, which is the only party that
     * knows which `ISceClock` the engine reads — see `StaticExecutionEngine`'s
     * `beginTurn()` for why it is the turn's reading rather than this
     * statement's.
     */
    std::string scheduleEventAt(EventType event, uint64_t fireTimeUs, const std::string &sendId = "",
                                const std::string &eventData = "", const std::string &senderSessionId = "") {
        return core_.schedule(std::move(event), fireTimeUs, sendId, eventData, nullptr, senderSessionId);
    }

    /**
     * @brief §scxml-6.2: queue a delayed send whose target is not this
     *        session's own external queue, to be delivered there when due
     *
     * The same queue as `scheduleEventAt`, so one deadline order, one
     * `<cancel sendid>` path (§scxml-6.3) and one `nextFireTime()` cover it.
     * `event` is this machine's own spelling of the event, used when the route
     * is this session's internal queue.
     */
    std::string scheduleRoutedAt(EventType event, uint64_t fireTimeUs, const std::string &sendId,
                                 const std::string &eventData, const std::string &senderSessionId,
                                 ScheduledRoute route) {
        return core_.schedule(std::move(event), fireTimeUs, sendId, eventData, nullptr, senderSessionId,
                              std::make_shared<const ScheduledRoute>(std::move(route)));
    }

    /**
     * @brief §scxml-6.2.4 + §scxml-6.2.5: queue a host-served `<send>` to be
     *        performed at `fireTimeUs` on the engine's clock
     *
     * The delayed twin of the immediate dispatch a generated send site makes.
     * It goes in the same queue as `scheduleEventAt`, so `cancelEvent()` drops
     * it (§scxml-6.3) and `nextFireTime()` counts it — the properties that make
     * a delayed host-served send an ordinary delayed send rather than a private
     * arrangement between the engine and one processor.
     */
    std::string scheduleHostSendAt(std::shared_ptr<const HostSendRequest> request, uint64_t fireTimeUs,
                                   const std::string &sendId = "") {
        return core_.schedule(EventType{}, fireTimeUs, sendId, std::string{}, std::move(request));
    }

    /**
     * @brief Arm a host-run invocation start's deadline at `fireTimeUs` —
     *        see `SchedulerQueueCore::scheduleHostInvokeDeadline`
     */
    void scheduleHostInvokeDeadlineAt(uint64_t token, std::shared_ptr<const HostInvokeDeadline> deadline,
                                      uint64_t fireTimeUs) {
        core_.scheduleHostInvokeDeadline(fireTimeUs, token, std::move(deadline));
    }

    /**
     * @brief Drop start `token`'s pending deadline — see
     *        `SchedulerQueueCore::dropHostInvokeDeadline`
     */
    void dropHostInvokeDeadline(uint64_t token) {
        core_.dropHostInvokeDeadline(token);
    }

    /**
     * @brief When start `token`'s pending deadline comes due — see
     *        `SchedulerQueueCore::hostInvokeDeadlineDueAt`
     */
    std::optional<uint64_t> hostInvokeDeadlineDueAt(uint64_t token) const {
        return core_.hostInvokeDeadlineDueAt(token);
    }

    bool hasReadyEvents(uint64_t nowUs) const {
        return core_.hasReadyEvents(nowUs);
    }

    bool popReadyEvent(uint64_t nowUs, EventType &outEvent, std::string &outEventData) {
        return core_.popReadyEvent(nowUs, outEvent, outEventData);
    }

    /**
     * @brief Pop the next event due with the metadata it was scheduled with —
     *        its sendid (§scxml-5.10.1) and its origin (§scxml-C-1)
     */
    bool popReadyEvent(uint64_t nowUs, EventType &outEvent, std::string &outEventData, std::string &outSendId,
                       std::string &outSender) {
        return core_.popReadyEvent(nowUs, outEvent, outEventData, outSendId, outSender);
    }

    /**
     * @brief Pop the act due first — see `SchedulerQueueCore::popReadyAct`
     */
    bool popReadyAct(uint64_t nowUs, EventType &outEvent, std::string &outEventData,
                     std::shared_ptr<const HostSendRequest> &outHostSend) {
        std::string sendId;
        return core_.popReadyAct(nowUs, outEvent, outEventData, sendId, outHostSend);
    }

    /**
     * @brief Pop the act due first, a host-run invocation's deadline included
     */
    bool popReadyAct(uint64_t nowUs, EventType &outEvent, std::string &outEventData,
                     std::shared_ptr<const HostSendRequest> &outHostSend,
                     std::shared_ptr<const HostInvokeDeadline> &outDeadline) {
        std::string sendId;
        return core_.popReadyAct(nowUs, outEvent, outEventData, sendId, outHostSend, outDeadline);
    }

    /**
     * @brief Pop the act due first with the metadata an event was scheduled
     *        with — its sendid (§scxml-5.10.1) and its origin (§scxml-C-1)
     */
    bool popReadyAct(uint64_t nowUs, EventType &outEvent, std::string &outEventData, std::string &outSendId,
                     std::string &outSender, std::shared_ptr<const HostSendRequest> &outHostSend,
                     std::shared_ptr<const HostInvokeDeadline> &outDeadline) {
        return core_.popReadyAct(nowUs, outEvent, outEventData, outSendId, outSender, outHostSend, outDeadline);
    }

    /**
     * @brief Pop the act due first with the target a delayed send resolved
     *        (§scxml-6.2) — null for this session's own external queue
     */
    bool popReadyAct(uint64_t nowUs, EventType &outEvent, std::string &outEventData, std::string &outSendId,
                     std::string &outSender, std::shared_ptr<const HostSendRequest> &outHostSend,
                     std::shared_ptr<const HostInvokeDeadline> &outDeadline,
                     std::shared_ptr<const ScheduledRoute> &outRoute) {
        return core_.popReadyAct(nowUs, outEvent, outEventData, outSendId, outSender, outHostSend, outDeadline,
                                 outRoute);
    }

    bool hasPendingEvents() const {
        return core_.hasPendingEvents();
    }

    /**
     * @brief The entry `popReadyAct` would take next, left where it is — see
     *        `SchedulerQueueCore::peekReady`
     */
    using ReadyHead = typename SchedulerQueueCore<EventType, std::string>::ReadyHead;

    std::optional<ReadyHead> peekReady(uint64_t nowUs) const {
        return core_.peekReady(nowUs);
    }

    /**
     * @brief When the earliest still-queued entry comes due (`std::nullopt` if none)
     */
    std::optional<uint64_t> nextFireTime() const {
        return core_.nextFireTime();
    }

    bool cancelEvent(const std::string &sendId) {
        return core_.cancel(sendId);
    }

    /**
     * @brief Every entry still queued, in the order the queue would deliver them
     *        — see `SchedulerQueueCore::pending`
     */
    using PendingEntry = typename SchedulerQueueCore<EventType, std::string>::ScheduledEntry;

    std::vector<PendingEntry> pending() const {
        return core_.pending();
    }

    bool isCancelled(const std::string &sendId) const {
        return !core_.hasEvent(sendId);
    }

    void clear() {
        core_.clear();
    }

private:
    SchedulerQueueCore<EventType, std::string> core_;
};

}  // namespace SCE

#endif  // SCE_CPP_COMMON_SEND_SCHEDULING_HELPER_H
