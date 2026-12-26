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

#ifndef SCE_CPP_COMMON_EVENT_METADATA_HELPER_H
#define SCE_CPP_COMMON_EVENT_METADATA_HELPER_H

#include "SCXMLTypes.h"
#include "common/EventDataHelper.h"
#include "core/EventOrigin.h"
#include "core/InvokeHelper.h"
#include "core/StatePolicyConcepts.h"
#include <any>
#include <optional>
#include <string>
#include <type_traits>
#include <utility>

// Forward declaration to avoid circular dependency
namespace SCE::Static {
template <typename StatePolicy> class StaticExecutionEngine;
}  // namespace SCE::Static

namespace SCE::Common {

// ═══════════════════════════════════════════════════════════════════════════════
// C++17-compatible member detection traits for policy metadata fields
//
// These replace inline `if constexpr (requires { ... })` expressions with
// portable void_t-based SFINAE traits that work in both C++17 and C++20.
// ═══════════════════════════════════════════════════════════════════════════════
namespace detail {

template <typename P, typename = void> struct has_pendingEventData : std::false_type {};

template <typename P>
struct has_pendingEventData<P, std::void_t<decltype(std::declval<P>().pendingEventData_)>> : std::true_type {};

template <typename P, typename = void> struct has_pendingEventOrigin : std::false_type {};

template <typename P>
struct has_pendingEventOrigin<P, std::void_t<decltype(std::declval<P>().pendingEventOrigin_)>> : std::true_type {};

template <typename P, typename = void> struct has_pendingEventSendId : std::false_type {};

template <typename P>
struct has_pendingEventSendId<P, std::void_t<decltype(std::declval<P>().pendingEventSendId_)>> : std::true_type {};

template <typename P, typename = void> struct has_pendingEventType : std::false_type {};

template <typename P>
struct has_pendingEventType<P, std::void_t<decltype(std::declval<P>().pendingEventType_)>> : std::true_type {};

template <typename P, typename = void> struct has_pendingEventInvokeId : std::false_type {};

template <typename P>
struct has_pendingEventInvokeId<P, std::void_t<decltype(std::declval<P>().pendingEventInvokeId_)>> : std::true_type {};

template <typename P, typename = void> struct has_pendingEventTypedData : std::false_type {};

template <typename P>
struct has_pendingEventTypedData<P, std::void_t<decltype(std::declval<P>().pendingEventTypedData_)>> : std::true_type {
};

template <typename P, typename = void> struct has_pendingEventName : std::false_type {};

template <typename P>
struct has_pendingEventName<P, std::void_t<decltype(std::declval<P>().pendingEventName_)>> : std::true_type {};

// §scxml-5.10: the name an event arrived under when it is not the one its enum member
// carries (see EventWithMetadata::name); present on a policy that binds `_event.name`.
template <typename P, typename = void> struct has_pendingEventArrivalName : std::false_type {};

template <typename P>
struct has_pendingEventArrivalName<P, std::void_t<decltype(std::declval<P>().pendingEventArrivalName_)>>
    : std::true_type {};

// NL→IR Item C1 Path A (EventSchema native lowering): detect the generated
// policy's typed-payload bind hook. Present only on a policy whose statechart
// reads a typed `_event.data.<field>` guard that lowered natively; when absent
// the if-constexpr block below is a no-op, so every existing policy is
// unaffected.
//
// ⚠ The hook takes the WHOLE dequeued event, not just its `std::any` carrier:
// binding the typed view needs the event's name — to know which schema its data
// must read as — and its `data`, which is what every producer but the generated
// inject seam fills. It answers with the sentence saying why it could not bind,
// empty when it did, and the ENGINE turns that into `error.execution`.
template <typename P, typename M, typename = void> struct has_populateTypedPayload : std::false_type {};

template <typename P, typename M>
struct has_populateTypedPayload<
    P, M, std::void_t<decltype(std::declval<P &>().populateTypedPayload(std::declval<const M &>()))>> : std::true_type {
};

// docs/adr/0111, D7; docs/adr/0233, D9 step 2: detect the generated policy's
// hook that lets go of each byte string lent on the bound typed `_event.data`
// holds, the hold of the slot a pool lent it in released. Present only on a
// policy whose events hold one; the engine calls it where an event ends.
template <typename P, typename = void> struct has_releaseLentData : std::false_type {};

template <typename P>
struct has_releaseLentData<P, std::void_t<decltype(std::declval<P &>().releaseLentData())>> : std::true_type {};

}  // namespace detail

/**
 * @brief Helper for §scxml-5.10 event metadata management
 *
 * Provides Single Source of Truth for event metadata operations across
 * Interpreter and AOT (Static) engines, following ARCHITECTURE.md Zero Duplication Principle.
 *
 * §scxml-5.10: The System Variables (_event object)
 * §scxml-5.10.1: Event Descriptor fields (name, data, type, sendid, origin, origintype, invokeid)
 *
 * Related Helpers:
 * - SendHelper: send action support
 * - ForeachHelper: foreach iteration
 * - GuardHelper: conditional guard evaluation
 *
 * @example Interpreter Engine Usage
 * @code
 * auto event = std::make_shared<Event>("foo", "external");
 * EventMetadataHelper::setEventMetadata(
 *     *event,
 *     IOProcessorHelper::scxmlOrigin("sm_session_123"),  // origin and origintype
 *     "send_456",                                        // sendId
 *     "invoke_789"                                       // invokeId
 * );
 * @endcode
 *
 * @example AOT Engine Usage
 * @code
 * EventWithMetadata eventWrapper(Event::Foo, "data", IOProcessorHelper::scxmlOrigin("origin_session"),
 *                                "send_id", "external");
 * EventMetadataHelper::populatePolicyFromMetadata(policy_, eventWrapper);
 * // Now policy_.pendingEventOrigin_ holds that pair, etc.
 * @endcode
 */
class EventMetadataHelper {
public:
    /**
     * @brief Set all §scxml-5.10.1 event metadata fields on Event object
     *
     * Used by Interpreter engine to populate Event Descriptor fields.
     * Follows §scxml-5.10.1 specification for event metadata structure.
     *
     * @param event Event object to populate (must be valid reference)
     * @param origin §scxml-5.10.1: the reply address the delivering processor
     *        wrote (test336) — `_event.origin` and `_event.origintype` as one
     *        pair (docs/adr/0090), or none, which leaves both fields empty
     * @param sendId §scxml-5.10.1: Send action identifier (test332)
     * @param invokeId §scxml-5.10.1: Invoke element identifier
     *
     * @note Empty strings are allowed for optional fields
     * @note This is a Single Source of Truth for metadata setting across engines
     */
    static void setEventMetadata(Event &event, const std::optional<Core::EventOrigin> &origin = std::nullopt,
                                 const std::string &sendId = "", const std::string &invokeId = "") {
        // §scxml-5.10.1: both fields from the one pair, so they cannot disagree
        if (origin.has_value()) {
            event.setOrigin(origin->address);
            event.setOriginType(origin->processor);
        }

        // §scxml-5.10.1: Set sendId if provided (test332)
        if (!sendId.empty()) {
            event.setSendId(sendId);
        }

        // §scxml-5.10.1: Set invokeId if provided
        if (!invokeId.empty()) {
            event.setInvokeId(invokeId);
        }
    }

    /**
     * @brief Populate AOT engine policy from EventWithMetadata wrapper
     *
     * Used by AOT (Static) engine to extract metadata from queue and store in policy
     * for _event variable binding. Follows §scxml-5.10 event descriptor semantics.
     *
     * This method uses type traits to check if policy has the required fields,
     * allowing it to work with policies that may not have all metadata fields.
     *
     * @tparam Policy AOT engine policy type (must have pendingEvent* fields)
     * @param policy Policy instance to populate
     * @param metadata EventWithMetadata wrapper from event queue
     *
     * @note Uses if constexpr to conditionally populate only existing fields
     * @note Preserves metadata across event processing cycles (INCOMING event properties)
     *
     * @example
     * @code
     * // In StaticExecutionEngine::processInternalQueue()
     * EventWithMetadata eventWithMeta = queue.pop();
     * EventMetadataHelper::populatePolicyFromMetadata(policy_, eventWithMeta);
     * // Now policy_ has all metadata fields set for _event binding
     * @endcode
     */
    template <typename Policy, typename EventType>
    static void
    populatePolicyFromMetadata(Policy &policy,
                               const typename SCE::Static::StaticExecutionEngine<Policy>::EventWithMetadata &metadata) {
        // §scxml-5.10: Set the arrival name for _event.name — empty when the enum
        // member's own name is the name the event was sent under
        if constexpr (detail::has_pendingEventArrivalName<Policy>::value) {
            policy.pendingEventArrivalName_ = metadata.name;
        }

        // §scxml-5.10: Set pending event data for _event.data access (test176)
        if constexpr (detail::has_pendingEventData<Policy>::value) {
            policy.pendingEventData_ = metadata.data;
        }

        // §scxml-5.10.1: Set pending event origin for _event.origin and
        // _event.origintype access (test336), the one pair the event carries
        if constexpr (detail::has_pendingEventOrigin<Policy>::value) {
            policy.pendingEventOrigin_ = metadata.origin;
        }

        // §scxml-5.10.1: Set pending event sendId for _event.sendid access (test332)
        if constexpr (detail::has_pendingEventSendId<Policy>::value) {
            policy.pendingEventSendId_ = metadata.sendId;
        }

        // §scxml-5.10.1: Set pending event type for _event.type access (test331)
        if constexpr (detail::has_pendingEventType<Policy>::value) {
            policy.pendingEventType_ = metadata.type;
        }

        // §scxml-5.10.1: Set pending event invokeId for _event.invokeid access
        if constexpr (detail::has_pendingEventInvokeId<Policy>::value) {
            policy.pendingEventInvokeId_ = metadata.invokeId;
        }

        // §scxml-B-2: Set typed event data -- from explicit typedData or JSON parsing
        if constexpr (detail::has_pendingEventTypedData<Policy>::value) {
            if (metadata.typedData.has_value()) {
                policy.pendingEventTypedData_ = metadata.typedData;
            } else if (!metadata.data.empty()) {
                policy.pendingEventTypedData_ = EventDataHelper::jsonStringToScriptValue(metadata.data);
            }
        }

        // NL→IR Item C1 Path A: binding the typed `_event.data` view is NOT
        // done here. The bind can refuse — a payload that does not read as its
        // schema — and the answer to that is not §scxml-3.13's for a guard that
        // cannot be evaluated: the delivery is refused whole, with an
        // `error.execution` in its place (docs/adr/0086, section 4.2), which
        // only the engine can take. `StaticExecutionEngine::bindTypedPayload`
        // owns both halves, beside its own call to this function.
    }

    /**
     * @brief Clear all metadata fields in policy (§scxml-5.10)
     *
     * Called at the end of processTransition to clear _event binding for next cycle.
     * Follows §scxml-5.10 semantics: _event is bound only during transition processing.
     *
     * @tparam Policy AOT engine policy type
     * @param policy Policy instance to clear
     *
     * @note Uses if constexpr to conditionally clear only existing fields
     *
     * @example
     * @code
     * // In generated processTransition():
     * bool transitionTaken = processTransition(...);
     * EventMetadataHelper::clearPolicyMetadata(policy_);  // Clear for next cycle
     * @endcode
     */
    template <typename Policy> static void clearPolicyMetadata(Policy &policy) {
        // §scxml-5.10: Clear event name for next cycle
        if constexpr (detail::has_pendingEventName<Policy>::value) {
            policy.pendingEventName_.clear();
        }

        if constexpr (detail::has_pendingEventArrivalName<Policy>::value) {
            policy.pendingEventArrivalName_.clear();
        }

        // §scxml-5.10: Clear event data for next cycle
        if constexpr (detail::has_pendingEventData<Policy>::value) {
            policy.pendingEventData_.clear();
        }

        // §scxml-5.10.1: Clear event type for next cycle (test331)
        if constexpr (detail::has_pendingEventType<Policy>::value) {
            policy.pendingEventType_.clear();
        }

        // §scxml-5.10.1: Clear event sendId for next cycle (test332)
        if constexpr (detail::has_pendingEventSendId<Policy>::value) {
            policy.pendingEventSendId_.clear();
        }

        // §scxml-5.10.1: Clear event origin and origintype for next cycle (test336)
        if constexpr (detail::has_pendingEventOrigin<Policy>::value) {
            policy.pendingEventOrigin_.reset();
        }

        // §scxml-5.10.1: Clear event invokeId for next cycle
        if constexpr (detail::has_pendingEventInvokeId<Policy>::value) {
            policy.pendingEventInvokeId_.clear();
        }

        // §scxml-5.5: Clear typed event data for next cycle
        if constexpr (detail::has_pendingEventTypedData<Policy>::value) {
            policy.pendingEventTypedData_.reset();
        }
    }

    /**
     * @brief §scxml-6.4.3: Create done.invoke event with invokeId
     *
     * Single Source of Truth for done.invoke event metadata construction.
     * Complements InvokeHelper::createDoneInvokeEventName() (event name)
     * with EventMetadataHelper::createDoneInvokeEvent() (event metadata).
     *
     * ARCHITECTURE.md Compliance:
     * - Zero Duplication: Shared event metadata construction
     * - Single Source of Truth: §scxml-5.10.1 _event.invokeid requirement
     * - Helper Pattern: Follows SendHelper, InvokeHelper, DoneDataHelper
     *
     * @tparam EventEnum Event enumeration type (e.g., State machine's Event enum)
     * @tparam MetadataType EventWithMetadata structure type
     * @param event Event enum value (e.g., Event::Done_invoke, Event::Done_invoke_foo)
     * @param invokeId Invoke ID to populate _event.invokeid (§scxml-5.10.1)
     * @return EventWithMetadata with invokeId populated, all other fields empty
     *
     * @note All metadata fields except event and invokeId are empty strings
     * @note This is the canonical way to create done.invoke events across engines
     *
     * §scxml-5.10.1: "If this event is generated from an invoked child process,
     * the SCXML Processor MUST set this field to the invoke id of the invocation
     * that triggered the child process"
     *
     * @example AOT Static invoke completion callback
     * @code
     * // In entry_exit_actions.jinja2 - Pure Static invoke
     * auto doneEvent = ::SCE::Common::EventMetadataHelper::createDoneInvokeEvent<
     *     typename SelfType::Event, typename SelfType::EventWithMetadata>(
     *     Event::Done_invoke_foo, "foo");
     * self_->raiseExternal(doneEvent);
     * @endcode
     *
     * @example AOT Hybrid invoke completion callback
     * @code
     * // In entry_exit_actions.jinja2 - Static Hybrid invoke
     * auto doneEvent = ::SCE::Common::EventMetadataHelper::createDoneInvokeEvent<
     *     Event, typename Engine::EventWithMetadata>(
     *     Event::Done_invoke, "bar");
     * engine.raise(doneEvent);
     * @endcode
     *
     * @example Interpreter invoke completion
     * @code
     * // In InvokeExecutor.cpp - Interpreter engine
     * auto event = std::make_shared<Event>("done.invoke.foo", "platform");
     * EventMetadataHelper::setEventMetadata(*event, std::nullopt, "", "foo");
     * raiseExternal(event);
     * @endcode
     */
    template <typename EventEnum, typename MetadataType>
    static MetadataType createDoneInvokeEvent(EventEnum event, const std::string &invokeId) {
        MetadataType metadata(event,         // event - §scxml-6.4.3: done.invoke or done.invoke.id
                              "",            // data - empty (no donedata from child)
                              std::nullopt,  // origin - none: a platform event (§scxml-5.10.1)
                              "",            // sendId - empty (not a send event)
                              "",            // type - empty (internal event, not external)
                              invokeId,      // invokeId - §scxml-5.10.1: _event.invokeid field
                              ""             // target - empty (not a send event)
        );
        // §scxml-5.10: `_event.name` is the specific `done.invoke.<id>`, whichever
        // descriptor of the document (`done.invoke.<id>`, `done.invoke`, `done`) the
        // member the caller chose stands for. For the member that IS the specific
        // name this is the name it already has.
        metadata.name = ::SCE::Core::InvokeHelper::createDoneInvokeEventName(invokeId);
        return metadata;
    }

    /**
     * @brief §scxml-5.5 + 6.4.3: Create done.invoke event carrying donedata
     *
     * Overload of `createDoneInvokeEvent` that surfaces the child's
     * `<donedata>` payload on `_event.data` of the synthesized
     * `done.invoke.<id>` event. §scxml-5.5: the Processor MUST evaluate
     * donedata `<param>` / `<content>` children and place the resulting
     * data in `_event.data`; §scxml-5.10.1 pairs this with `_event.invokeid`.
     *
     * Shared across:
     *   - local invoke completion callback (`invoke_methods.jinja2`
     *     `setCompletionCallback`), which reads the child's
     *     `donedataAtFinal()` / `typedDonedataAtFinal()`;
     *   - SCE Mesh §mesh-9.6.2 wire-18 consumer (`onInvokeDone`), which rebuilds
     *     the payload from the envelope's `data` bytes — `typedData` left
     *     empty so `setPolicyMetadata` re-parses via
     *     `EventDataHelper::jsonStringToScriptValue`.
     *
     * @param typedData Structured payload for the local path (avoids a JSON
     *                  round-trip when the child engine is in-process). Pass
     *                  `std::nullopt` on the wire path — the parent's
     *                  `setPolicyMetadata` hydrates `typedData` from `data`.
     */
    template <typename EventEnum, typename MetadataType>
    static MetadataType createDoneInvokeEvent(EventEnum event, const std::string &invokeId, const std::string &data,
                                              std::optional<ScriptValue> typedData = std::nullopt) {
        MetadataType metadata(event,         // event - §scxml-6.4.3
                              data,          // data - §scxml-5.5 donedata payload
                              std::nullopt,  // origin - none: a platform event
                              "",            // sendId
                              "",            // type
                              invokeId,      // invokeId - §scxml-5.10.1
                              ""             // target
        );
        metadata.typedData = std::move(typedData);
        // §scxml-5.10: the specific name, as in the overload above.
        metadata.name = ::SCE::Core::InvokeHelper::createDoneInvokeEventName(invokeId);
        return metadata;
    }
};

}  // namespace SCE::Common

#endif  // SCE_CPP_COMMON_EVENT_METADATA_HELPER_H
