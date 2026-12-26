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

#ifndef SCE_CPP_CORE_HISTORY_HELPER_H
#define SCE_CPP_CORE_HISTORY_HELPER_H

#include "types.h"
#include <algorithm>
#include <optional>
#include <unordered_set>
#include <vector>

namespace SCE::Core::HistoryHelper {

/**
 * @brief §scxml-3.10: Filter states for shallow history recording
 *
 * Shallow history records only immediate child states of the parent compound state.
 *
 * @tparam StateType Enum or string type for state representation
 * @tparam GetParentFunc Function type: std::optional<StateType>(StateType) -> parent state
 * @param activeStates All currently active states
 * @param parentState Parent compound state whose history is being recorded
 * @param getParent Function to get parent of a state
 * @return Filtered states (immediate children only)
 */
template <typename StateType, typename GetParentFunc>
std::vector<StateType> filterShallowHistory(const std::vector<StateType> &activeStates, StateType parentState,
                                            GetParentFunc getParent) {
    std::vector<StateType> filteredStates;

    // §scxml-3.10: Shallow history records only direct children
    for (const auto &state : activeStates) {
        auto parent = getParent(state);
        if (parent.has_value() && parent.value() == parentState) {
            filteredStates.push_back(state);
        }
    }

    return filteredStates;
}

/**
 * @brief Check if a state is a descendant of a parent state
 *
 * @tparam StateType Enum or string type for state representation
 * @tparam GetParentFunc Function type: std::optional<StateType>(StateType) -> parent state
 * @param state State to check
 * @param parentState Potential ancestor state
 * @param getParent Function to get parent of a state
 * @return true if state is a descendant of parentState
 */
template <typename StateType, typename GetParentFunc>
bool isDescendant(StateType state, StateType parentState, GetParentFunc getParent) {
    if (state == parentState) {
        return false;  // A state is not a descendant of itself
    }

    // Walk up the parent chain
    auto current = getParent(state);
    while (current.has_value()) {
        if (current.value() == parentState) {
            return true;
        }
        current = getParent(current.value());
    }

    return false;
}

/**
 * @brief §scxml-3.10: Filter states for deep history recording
 *
 * Deep history records all leaf (atomic) descendant states of the parent compound state.
 * A leaf state is one that has no active child states in the current configuration.
 *
 * @tparam StateType Enum or string type for state representation
 * @tparam GetParentFunc Function type: std::optional<StateType>(StateType) -> parent state
 * @param activeStates All currently active states (set for O(1) lookup)
 * @param parentState Parent compound state whose history is being recorded
 * @param getParent Function to get parent of a state
 * @return Filtered states (leaf descendants only)
 */
template <typename StateType, typename GetParentFunc>
std::vector<StateType> filterDeepHistory(const std::vector<StateType> &activeStates, StateType parentState,
                                         GetParentFunc getParent) {
    std::vector<StateType> filteredStates;

    // §scxml-3.10: Deep history records deepest active descendant configuration
    // We keep only leaf states (no active children) that are descendants of parent

    // Convert to set for O(1) lookup when checking if children are active
    std::unordered_set<StateType> activeStateSet(activeStates.begin(), activeStates.end());

    for (const auto &state : activeStates) {
        // Check if this state is a descendant of the parent
        if (!isDescendant(state, parentState, getParent)) {
            continue;
        }

        // Check if this is a leaf state (no active children)
        // Since we don't have access to state structure in AOT, we check if any
        // other active state is a child of this state
        bool isLeaf = true;
        for (const auto &otherState : activeStates) {
            if (otherState == state) {
                continue;
            }
            auto otherParent = getParent(otherState);
            if (otherParent.has_value() && otherParent.value() == state) {
                isLeaf = false;
                break;
            }
        }

        if (isLeaf) {
            filteredStates.push_back(state);
        }
    }

    return filteredStates;
}

}  // namespace SCE::Core::HistoryHelper

#endif  // SCE_CPP_CORE_HISTORY_HELPER_H
