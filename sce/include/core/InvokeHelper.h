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
//   Individual: $100 cumulative
//   Enterprise: $500 cumulative
//   Contact: https://github.com/newmassrael
//
// Full terms: https://github.com/newmassrael/scxml-core-engine/blob/main/LICENSE

#ifndef SCE_CPP_CORE_INVOKE_HELPER_H
#define SCE_CPP_CORE_INVOKE_HELPER_H

#include "core/LogMacros.h"
#include <algorithm>
#include <string>
#include <string_view>
#include <vector>

namespace SCE::Core {

/**
 * @brief Single Source of Truth for §scxml-6.4 invoke lifecycle management
 *
 * ARCHITECTURE.md Compliance:
 * - Zero Duplication: Shared between Interpreter and AOT engines
 * - Single Source of Truth: §scxml-6.4 defer/cancel/execute algorithm
 * - Helper Function Pattern: Follows SendHelper, ForeachHelper, GuardHelper
 *
 * §scxml-6.4: Invoke elements in states entered-but-not-exited during a macrostep
 * are executed at the end of that macrostep. This ensures correct timing:
 * 1. Entry: Defer invoke (add to pending list)
 * 2. Exit: Cancel pending invoke (remove from pending list)
 * 3. Macrostep End: Execute all pending invokes (entered-and-not-exited states only)
 *
 * This pattern prevents invoking in states that are immediately exited, which would
 * violate W3C SCXML semantics (e.g., test 422 - invoke in s11 should not execute
 * because s11 is exited before macrostep completes).
 */
class InvokeHelper {
public:
    /**
     * @brief §scxml-6.4: Defer invoke execution until macrostep end
     *
     * Template parameters:
     * @tparam PendingContainer Container type (std::vector<PendingInvoke>)
     * @tparam InvokeInfo Invoke information structure (must have invokeId, state fields)
     *
     * @param pending Container to store deferred invokes
     * @param invokeInfo Invoke information to defer
     *
     * Usage (AOT):
     * @code
     * struct PendingInvoke { std::string invokeId; State state; };
     * std::vector<PendingInvoke> pending;
     * InvokeHelper::deferInvoke(pending, {"s1_invoke_0", State::S1});
     * @endcode
     *
     * Usage (Interpreter):
     * @code
     * struct PendingInvoke { std::string invokeId; int stateId; };
     * std::vector<PendingInvoke> pending;
     * InvokeHelper::deferInvoke(pending, {"invoke_1", 42});
     * @endcode
     *
     * Appendix D declares `statesToInvoke` a *set*, and `enterStates`
     * schedules with `statesToInvoke.add(s)` — scheduling a state
     * that is already scheduled is a no-op there. A plain container loses that,
     * and one entry can reach this function more than once: an engine that
     * signals entry through both an onentry hook and a dedicated invoke-defer
     * hook calls it twice for the same atomic state. The duplicate then reaches
     * `executeInvoke` twice and only survives because that layer refuses an
     * already-active id — a defensive guard doing the set's job, and one that
     * would equally hide a genuine double invocation. Keeping the container a
     * set here is what makes that guard redundant rather than load-bearing.
     *
     * @return true if the invoke was newly scheduled, false if it was already
     *         pending for the same state (identity is `state` + `invokeId`, so
     *         callers must give sibling invokes in one state distinct ids)
     */
    template <typename PendingContainer, typename InvokeInfo>
    static bool deferInvoke(PendingContainer &pending, const InvokeInfo &invokeInfo) {
        // §scxml-D-GlobalVariables: `statesToInvoke` is a set, so a repeated
        // schedule for the same state is a no-op rather than a second entry.
        const bool alreadyPending = std::any_of(pending.begin(), pending.end(), [&invokeInfo](const auto &p) {
            return p.state == invokeInfo.state && p.invokeId == invokeInfo.invokeId;
        });
        if (alreadyPending) {
            SCE_LOG_DEBUG("InvokeHelper: Invoke {} already pending for this state, not scheduling again",
                          invokeInfo.invokeId);
            return false;
        }

        pending.push_back(invokeInfo);
        // Note: state logging omitted - enum (AOT) not fmt-formattable, string (Interpreter) handled separately
        SCE_LOG_DEBUG("InvokeHelper: Deferred invoke {}", invokeInfo.invokeId);
        return true;
    }

    /**
     * @brief §scxml-6.4: Cancel pending invokes for exited state
     *
     * When a state is exited during a macrostep, its pending invokes must be cancelled
     * to ensure only entered-and-not-exited states have their invokes executed.
     *
     * Template parameters:
     * @tparam PendingContainer Container type (std::vector<PendingInvoke>)
     * @tparam State State type (enum for AOT, int for Interpreter)
     *
     * @param pending Container of deferred invokes
     * @param state State being exited
     *
     * Implementation: Uses std::remove_if + erase idiom for efficient batch removal
     *
     * Usage (AOT):
     * @code
     * InvokeHelper::cancelInvokesForState(pendingInvokes_, State::S11);
     * @endcode
     *
     * Usage (Interpreter):
     * @code
     * InvokeHelper::cancelInvokesForState(pendingInvokes_, 42);
     * @endcode
     */
    template <typename PendingContainer, typename State>
    static void cancelInvokesForState(PendingContainer &pending, State state) {
        auto it = std::remove_if(pending.begin(), pending.end(), [state](const auto &p) { return p.state == state; });

        if (it != pending.end()) {
            // Log cancellations for debugging (state omitted - not fmt-formattable for AOT enums)
            for (auto i = it; i != pending.end(); ++i) {
                SCE_LOG_DEBUG("InvokeHelper: Cancelled pending invoke {}", i->invokeId);
            }
            pending.erase(it, pending.end());
        }
    }

    /**
     * @brief §scxml-6.4: Execute all pending invokes at macrostep end
     *
     * After a macrostep completes (stable configuration reached), all invokes that
     * were deferred during entry actions are executed. This ensures correct W3C SCXML
     * semantics where only entered-and-not-exited states have active invokes.
     *
     * Template parameters:
     * @tparam PendingContainer Container type (std::vector<PendingInvoke>)
     * @tparam Executor Functor for executing individual invokes
     *
     * @param pending Container of deferred invokes (will be cleared)
     * @param executor Callable that executes a single invoke
     *                 Signature: void(const InvokeInfo&)
     *
     * Pattern: Copy-and-clear to prevent iterator invalidation during execution
     * (executing an invoke may trigger events that modify the pending list)
     *
     * Usage (AOT):
     * @code
     * InvokeHelper::executePendingInvokes(pendingInvokes_,
     *     [this, &engine](const PendingInvoke& p) {
     *         // Execute invoke for p.invokeId
     *         if (child_s1_invoke_0_) {
     *             if (child_s1_invoke_0_->initialize()) {
     *                 return;  // refused: its script session failed
     *             }
     *             if (child_s1_invoke_0_->isInFinalState()) {
     *                 engine.raise(Event::Done_invoke);
     *             }
     *         }
     *     });
     * @endcode
     *
     * Usage (Interpreter):
     * @code
     * InvokeHelper::executePendingInvokes(pendingInvokes_,
     *     [this](const PendingInvoke& p) {
     *         auto child = createChildStateMachine(p.invokeId);
     *         child->start();
     *     });
     * @endcode
     */
    template <typename PendingContainer, typename Executor>
    static void executePendingInvokes(PendingContainer &pending, Executor executor) {
        if (pending.empty()) {
            return;
        }

        SCE_LOG_DEBUG("InvokeHelper: Executing {} pending invokes", pending.size());

        // §scxml-6.4: Copy pending list to prevent iterator invalidation
        // Child state machines may raise events during initialization
        auto invokesToExecute = pending;
        pending.clear();

        // Execute each pending invoke
        for (const auto &invokeInfo : invokesToExecute) {
            // Note: state logging omitted - enum (AOT) not fmt-formattable, string (Interpreter) logged separately
            SCE_LOG_DEBUG("InvokeHelper: Starting invoke {}", invokeInfo.invokeId);
            try {
                executor(invokeInfo);
            } catch (const std::exception &e) {
                SCE_LOG_ERROR("InvokeHelper: Failed to execute invoke {}: {}", invokeInfo.invokeId, e.what());
                // Continue with remaining invokes (don't fail entire macrostep)
            }
        }
    }

    /**
     * @brief §scxml-6.4: Get count of pending invokes
     *
     * Utility for monitoring and debugging.
     *
     * @tparam PendingContainer Container type
     * @param pending Container of deferred invokes
     * @return Number of pending invokes
     */
    template <typename PendingContainer> static size_t getPendingCount(const PendingContainer &pending) {
        return pending.size();
    }

    /**
     * @brief §scxml-6.4: Check if specific invoke is pending
     *
     * Utility for debugging and assertions.
     *
     * @tparam PendingContainer Container type
     * @param pending Container of deferred invokes
     * @param invokeId Invoke ID to check
     * @return true if invoke is pending
     */
    template <typename PendingContainer>
    static bool isInvokePending(const PendingContainer &pending, const std::string &invokeId) {
        return std::any_of(pending.begin(), pending.end(),
                           [&invokeId](const auto &p) { return p.invokeId == invokeId; });
    }

    /**
     * @brief §scxml-6.4.3: Create done.invoke event name
     *
     * Single Source of Truth for done.invoke event naming logic.
     * Used by both Interpreter and AOT engines.
     *
     * §scxml-6.4.3: When an invoked child process completes, it generates
     * a done.invoke.{invokeid} event where invokeid is the ID of the invoke element.
     *
     * ARCHITECTURE.md Compliance:
     * - Zero Duplication: Shared naming logic between Interpreter and AOT
     * - Single Source of Truth: §scxml-6.4.3 event naming specification
     *
     * @param invokeId Invoke element identifier
     * @return Event name in "done.invoke.{invokeid}" format
     *
     * @example
     * @code
     * // Interpreter usage (InvokeExecutor.cpp)
     * std::string doneEvent = InvokeHelper::createDoneInvokeEventName("foo");
     * // Returns: "done.invoke.foo"
     *
     * // AOT usage (generated code)
     * std::string eventName = InvokeHelper::createDoneInvokeEventName("{{ invoke_info.invoke_id }}");
     * @endcode
     */
    static std::string createDoneInvokeEventName(const std::string &invokeId) {
        // §scxml-6.4.3: done.invoke.{invokeid} event naming
        return std::string(DONE_INVOKE_PREFIX) + invokeId;
    }

    /**
     * @brief §scxml-6.3.1: what every `done.invoke.<id>` begins with, spelled
     *        once so building the name and recognising it cannot disagree
     */
    static constexpr std::string_view DONE_INVOKE_PREFIX = "done.invoke.";

    /**
     * @brief §scxml-3.12.1: the generic completion descriptor
     *
     * A document that names no specific `done.invoke.<id>` matches every
     * completion through it, so it is the event a completion falls back to.
     */
    static constexpr std::string_view DONE_INVOKE_EVENT = "done.invoke";

    /**
     * @brief The event an invocation that did not finish raises instead of
     *        its completion
     *
     * A host-run invocation past its `_sce_deadline_ms`, named the way
     * `sce:mesh-rpc` names a request that ran out of time (SCE_MESH.md §9.5),
     * so a document handles the two alike. Specific form: `error.invoke.<id>`.
     */
    static constexpr std::string_view ERROR_INVOKE_PREFIX = "error.invoke.";

    /**
     * @brief The generic form of ERROR_INVOKE_PREFIX, for a document that names
     *        no specific `error.invoke.<id>` — as DONE_INVOKE_EVENT is for a
     *        completion
     */
    static constexpr std::string_view ERROR_INVOKE_EVENT = "error.invoke";

    /**
     * @brief §scxml-6.4.1: Validate invoke ID format
     *
     * Single Source of Truth for invoke ID validation.
     * Used by both Interpreter and AOT engines.
     *
     * §scxml-6.4.1: Invoke IDs must be unique within the session.
     * Format can be:
     * - User-provided ID (e.g., "foo", "myInvoke")
     * - Auto-generated ID (e.g., "stateid.platformid.index" format)
     *
     * ARCHITECTURE.md Compliance:
     * - Zero Duplication: Shared validation logic
     * - Single Source of Truth: §scxml-6.4.1 ID requirements
     *
     * @param invokeId Invoke element identifier to validate
     * @return true if valid (non-empty), false otherwise
     *
     * @example
     * @code
     * // Validate user-provided ID
     * if (!InvokeHelper::isValidInvokeId(userProvidedId)) {
     *     throw std::invalid_argument("§scxml-6.4.1: Invoke ID must not be empty");
     * }
     *
     * // Validate auto-generated ID
     * std::string autoId = "s0.123456789._invoke_0";
     * assert(InvokeHelper::isValidInvokeId(autoId));
     * @endcode
     */
    static bool isValidInvokeId(const std::string &invokeId) {
        // §scxml-6.4.1: Invoke ID must not be empty
        // Both user-provided and auto-generated IDs must satisfy this requirement
        return !invokeId.empty();
    }
};

}  // namespace SCE::Core

#endif  // SCE_CPP_CORE_INVOKE_HELPER_H
