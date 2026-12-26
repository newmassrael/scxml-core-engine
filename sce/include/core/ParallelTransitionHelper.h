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

#ifndef SCE_CPP_CORE_PARALLEL_TRANSITION_HELPER_H
#define SCE_CPP_CORE_PARALLEL_TRANSITION_HELPER_H

#include "core/HierarchicalStateHelper.h"
#include "core/StatePolicyConcepts.h"
#include <algorithm>
#include <optional>
#include <unordered_set>
#include <vector>

namespace SCE::Core {

/**
 * @brief Appendix D's computeExitSet and getTransitionDomain, over a configuration
 *
 * @details
 * The appendix computes an exit set FROM THE CONFIGURATION: for a transition
 * that has a target, it is every active state that is a proper descendant of
 * the transition's domain. Walking only the source's own ancestor chain answers
 * that same set in a machine whose configuration is a single chain, and a
 * strictly smaller one the moment a `<parallel>` is active below the domain --
 * the sibling regions are descendants of the domain too, and the chain never
 * reaches them.
 *
 * The gap is not cosmetic. `removeConflictingTransitions` decides conflict by
 * INTERSECTING these sets, so a chain-shaped exit set makes a transition that
 * tears a whole `<parallel>` down look disjoint from the sibling region's
 * transition on the same event.
 *
 * Lambda-injected so the Interpreter (states are `std::string`) and the AOT
 * engine (states are an enum) share one implementation -- the same shape
 * `ConflictResolutionAlgorithms` uses, and the reason this engine's conflict
 * set and its microstep set are now one procedure rather than two that agree
 * only where no `<parallel>` is active.
 */
struct ExitSetAlgorithms {
    /**
     * @brief Appendix D's getTransitionDomain
     *
     * @param isDomainCandidate `isCompoundStateOrScxmlElement`; a `<parallel>` answers false
     * @return The domain, or std::nullopt when it is the `<scxml>` element --
     *         which has no state identifier in either engine, and which callers
     *         read as "every active state lies below it"
     */
    template <typename StateType, typename GetParentFn, typename IsDomainCandidateFn>
    [[nodiscard]] static std::optional<StateType>
    getTransitionDomain(const StateType &source, const std::vector<StateType> &targets, bool isInternal,
                        GetParentFn getParent, IsDomainCandidateFn isDomainCandidate) {
        const auto containedBy = [&](const StateType &ancestor) {
            return std::all_of(targets.begin(), targets.end(), [&](const StateType &target) {
                return HierarchicalAlgorithms::isDescendantOf(target, ancestor, getParent);
            });
        };

        // §scxml-D-getTransitionDomain: an internal transition whose targets all
        // lie below a compound source has the SOURCE as its domain, so the
        // source stays active and only its active descendants are exited. That
        // is not the same as exiting nothing: a transition rooted at one of
        // those descendants exits it too, and the appendix expects the two to be
        // found in conflict.
        if (isInternal && !targets.empty() && isDomainCandidate(source) && containedBy(source)) {
            return source;
        }

        // §scxml-D-findLCCA over the source and EVERY target at once -- the
        // first legal candidate that contains all of them. Combining pairwise
        // answers can only widen the domain.
        StateType current = source;
        while (true) {
            auto parent = getParent(current);
            if (!parent.has_value()) {
                return std::nullopt;  // Out of proper ancestors: the domain is the <scxml> element.
            }
            current = parent.value();

            if (!isDomainCandidate(current)) {
                continue;  // A <parallel> is not a domain.
            }
            if (containedBy(current)) {
                return current;
            }
        }
    }

    /**
     * @brief Appendix D's computeExitSet: the active proper descendants of the domain
     *
     * @param configuration The states currently active — the appendix's `configuration`
     * @return The exited states, in the configuration's own order
     */
    template <typename StateType, typename GetParentFn, typename IsDomainCandidateFn>
    [[nodiscard]] static std::vector<StateType>
    computeExitSet(const StateType &source, const std::vector<StateType> &targets, bool isInternal, bool isTargetless,
                   const std::vector<StateType> &configuration, GetParentFn getParent,
                   IsDomainCandidateFn isDomainCandidate) {
        std::vector<StateType> exitSet;

        // §scxml-D-computeExitSet: the appendix guards the whole computation
        // with `if t.target`, so a transition without one exits nothing at all
        // and can therefore never be preempted.
        if (isTargetless || targets.empty()) {
            return exitSet;
        }

        const auto domain = getTransitionDomain(source, targets, isInternal, getParent, isDomainCandidate);

        exitSet.reserve(configuration.size());
        for (const auto &state : configuration) {
            if (!domain.has_value()) {
                // The domain is the <scxml> element and every active state is a
                // descendant of it -- the sibling regions of an enclosing
                // `<parallel>` included.
                exitSet.push_back(state);
                continue;
            }
            if (state == domain.value()) {
                continue;  // The domain itself is not exited.
            }
            if (HierarchicalAlgorithms::isDescendantOf(state, domain.value(), getParent)) {
                exitSet.push_back(state);
            }
        }

        return exitSet;
    }

    /**
     * @brief Appendix D's computeExitSet over a LIST of transitions, in exitOrder
     *
     * @param transitions Each with `source`, EFFECTIVE `targets`, `isInternal`
     *        and `isTargetless` — the fields `ParallelTransitionHelper::Transition`
     *        carries
     * @param documentOrder `(const StateType&) -> int`, the pre-order position
     * @return The states to exit, in the order they are exited
     */
    template <typename StateType, typename Transitions, typename GetParentFn, typename IsDomainCandidateFn,
              typename DocumentOrderFn>
    [[nodiscard]] static std::vector<StateType>
    computeStatesToExit(const Transitions &transitions, const std::vector<StateType> &configuration,
                        GetParentFn getParent, IsDomainCandidateFn isDomainCandidate, DocumentOrderFn documentOrder) {
        // §scxml-D-computeExitSet takes the microstep's whole transition list
        // and unions the exit sets; the appendix's exitStates exits that union
        // in exitOrder — descendants before their ancestors and reverse
        // document order among the rest, which together are exactly reverse
        // document order.
        std::vector<StateType> statesToExit;
        for (const auto &transition : transitions) {
            for (const auto &state :
                 computeExitSet(transition.source, transition.targets, transition.isInternal, transition.isTargetless,
                                configuration, getParent, isDomainCandidate)) {
                if (std::find(statesToExit.begin(), statesToExit.end(), state) == statesToExit.end()) {
                    statesToExit.push_back(state);
                }
            }
        }
        std::sort(statesToExit.begin(), statesToExit.end(), [&documentOrder](const StateType &a, const StateType &b) {
            return documentOrder(a) > documentOrder(b);
        });
        return statesToExit;
    }
};

/**
 * @brief Appendix D's exit set, bound to a StatePolicy
 *
 * The exit set is what a microstep exits and what conflict resolution
 * intersects; the resolver itself is ConflictResolutionHelper's, and this
 * class does not decide conflicts.
 *
 * Shared between Interpreter and AOT engines following Zero Duplication Principle.
 */
class ParallelTransitionHelper {
public:
    /**
     * @brief What a transition's exit set is computed from
     *
     * `targets` are the EFFECTIVE targets — a `<history>` already
     * dereferenced to what it recorded or to its default — because the
     * domain, and so the exit set, is a question about the states the
     * transition will actually enter.
     */
    template <typename StateType> struct Transition {
        StateType source;                       // Source state
        std::vector<StateType> targets;         // Target states
        std::unordered_set<StateType> exitSet;  // States exited by this transition

        // §scxml-3.13: Additional metadata for AOT engine compatibility
        int transitionIndex = 0;    // Index for executeTransitionActions
        bool hasActions = false;    // Whether transition has executable content
        bool isInternal = false;    // §scxml-3.13: Whether transition is type="internal"
        bool isTargetless = false;  // §scxml-3.13: Whether transition has no target (consumes event only)

        Transition() = default;

        Transition(StateType src, std::vector<StateType> tgts) : source(src), targets(std::move(tgts)) {}

        // Constructor with full metadata (for AOT engine)
        Transition(StateType src, std::vector<StateType> tgts, int idx, bool actions, bool internal = false,
                   bool targetless = false)
            : source(src), targets(std::move(tgts)), transitionIndex(idx), hasActions(actions), isInternal(internal),
              isTargetless(targetless) {}
    };

    /**
     * @brief §scxml-D-computeExitSet: the active states this transition exits
     *
     * @details
     * The appendix reads the exit set off the CONFIGURATION -- every active
     * state that is a proper descendant of the transition's domain -- so this
     * needs the configuration and cannot be answered from the hierarchy alone.
     * Walking the source's own ancestor chain, which is what stood here, names
     * the same states only while no `<parallel>` is active below the domain; a
     * transition that tears one down then looked disjoint from the sibling
     * region's transition on the same event, and `removeConflictingTransitions`
     * intersects exactly this set.
     *
     * @tparam StateType State enum or identifier type
     * @tparam PolicyType Policy class with state hierarchy
     * @param transition Transition to compute exit set for
     * @param configuration The currently active states
     * @return Set of states that will be exited
     */
    template <typename StateType, typename PolicyType>
    static std::unordered_set<StateType> computeExitSet(const Transition<StateType> &transition,
                                                        const std::vector<StateType> &configuration) {
        static_assert(HierarchyPolicyTrait<PolicyType>::value,
                      "PolicyType must be a hierarchy policy: State, parents, child states in document order, "
                      "compound and parallel states (HierarchyPolicyTrait)");
        using Hierarchy = SCE::Core::HierarchicalStateHelper<PolicyType>;

        // ARCHITECTURE.md Zero Duplication: one appendix procedure, bound here
        // to a StatePolicy and in the Interpreter to lambdas over state IDs.
        const auto exited = ExitSetAlgorithms::computeExitSet(
            transition.source, transition.targets, transition.isInternal, transition.isTargetless, configuration,
            [](const StateType &s) { return PolicyType::getParent(s); },
            [](const StateType &s) { return Hierarchy::isTransitionDomainCandidate(s); });

        std::unordered_set<StateType> exitSet(exited.begin(), exited.end());

        return exitSet;
    }

    // Appendix D's removeConflictingTransitions lives in
    // ConflictResolutionHelper, where both engines reach it. A second resolver stood here -- a depth sort
    // and a greedy scan, which is not the appendix's ordered-set procedure -- and
    // nothing in the tree called it. It is gone rather than carried forward with
    // the configuration this exit set now needs: two implementations of one
    // appendix procedure can only drift, and the unreachable one drifts unseen.

    /**
     * @brief Compute and sort states to exit for microstep execution
     *
     * ARCHITECTURE.MD: Zero Duplication Principle - Shared exit computation logic
     * §scxml-D-computeExitSet Step 1: Collect unique source states from transitions
     * §scxml-3.13: Sort by reverse document order (deepest/rightmost first)
     *
     * @tparam StateType State enum or identifier type
     * @tparam PolicyType Policy class with getDocumentOrder()
     * @param transitions Transitions to execute, each with its EFFECTIVE targets
     * @param activeStates Current active states
     * @return States to exit in reverse document order
     */
    template <typename StateType, typename PolicyType>
    static std::vector<StateType> computeStatesToExit(const std::vector<Transition<StateType>> &transitions,
                                                      const std::vector<StateType> &activeStates) {
        static_assert(HierarchyPolicyTrait<PolicyType>::value,
                      "PolicyType must be a hierarchy policy: State, parents, child states in document order, "
                      "compound and parallel states (HierarchyPolicyTrait)");
        using Hierarchy = SCE::Core::HierarchicalStateHelper<PolicyType>;

        // §scxml-D-computeExitSet takes a LIST of transitions and unions their
        // exit sets. Each one is the same procedure conflict resolution
        // intersects -- the microstep and the resolver must not be able to
        // disagree about which states a transition exits, and they did while
        // this walked the configuration itself and `computeExitSet` walked the
        // source's ancestor chain.
        return ExitSetAlgorithms::computeStatesToExit(
            transitions, activeStates, [](const StateType &s) { return PolicyType::getParent(s); },
            [](const StateType &s) { return Hierarchy::isTransitionDomainCandidate(s); },
            [](const StateType &s) { return PolicyType::getDocumentOrder(s); });
    }

    // Two sorts stood here: transitions by source document order, for their
    // content, and by their FIRST target's document order, for their entry.
    // Neither is the appendix. §scxml-D-executeTransitionContent runs content
    // in the order the transitions were selected, which is not their sources'
    // document order once an ancestor's transition is reached from a later
    // region; and entry order is a property of the entry SET, computed whole
    // by `EntrySetAlgorithms::computeEntrySet`, which a sort over first
    // targets could only approximate for one target per transition.

    /**
     * @brief Sort states for exit by depth and document order
     *
     * ARCHITECTURE.MD: Zero Duplication Principle - Shared exit ordering logic
     * §scxml-3.13: States exit in order (deepest first, then reverse document order)
     * Shared between Interpreter and AOT engines.
     *
     * @tparam StateType State identifier type (string or enum)
     * @tparam GetDepthFunc Callable that returns depth for a state
     * @tparam GetDocOrderFunc Callable that returns document order for a state
     * @param states States to sort
     * @param getDepth Function to get state depth (0 = root)
     * @param getDocOrder Function to get document order
     * @return Sorted states (deepest first, reverse document order for same depth)
     */
    template <typename StateType, typename GetDepthFunc, typename GetDocOrderFunc>
    static std::vector<StateType> sortStatesForExit(std::vector<StateType> states, GetDepthFunc getDepth,
                                                    GetDocOrderFunc getDocOrder) {
        std::sort(states.begin(), states.end(), [&](const StateType &a, const StateType &b) {
            // §scxml-3.13: Primary sort by depth (deepest first)
            int depthA = getDepth(a);
            int depthB = getDepth(b);

            if (depthA != depthB) {
                return depthA > depthB;  // Deeper states exit first
            }

            // §scxml-3.13: Secondary sort by reverse document order
            return getDocOrder(a) > getDocOrder(b);  // Later states exit first
        });

        return states;
    }

    // §scxml-D-getTransitionDomain used to be spelled twice below this line --
    // `isInternalToDescendant` and `computeEffectiveLCA`, private helpers whose
    // only callers were the two exit-set walks above. Both now go through
    // `ExitSetAlgorithms::getTransitionDomain`, which is the one place the rule
    // is written and the one the Interpreter can reach as well.
};

}  // namespace SCE::Core

#endif  // SCE_CPP_CORE_PARALLEL_TRANSITION_HELPER_H
