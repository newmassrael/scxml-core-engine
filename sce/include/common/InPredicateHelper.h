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

#ifndef SCE_CPP_COMMON_IN_PREDICATE_HELPER_H
#define SCE_CPP_COMMON_IN_PREDICATE_HELPER_H

#include <string>
#include <vector>

namespace SCE::InPredicateHelper {

/**
 * @brief §scxml-5.9.1: Check if state is active (Single Source of Truth)
 *
 * ARCHITECTURE.md Zero Duplication Principle: Shared logic for In() predicate
 * between Interpreter and AOT engines. Both engines must use this Helper to
 * avoid duplicating state membership checking logic.
 *
 * This Helper follows the established pattern of GuardHelper, DataModelInitHelper,
 * and other Helpers that provide Single Source of Truth for shared algorithms.
 *
 * @tparam StateType Type representing a state (e.g., State enum, std::string)
 * @tparam StateGetter Callable that converts StateType to state name string
 * @param activeStates Vector of currently active states
 * @param getStateName Function/lambda to convert state to string name
 * @param stateId State ID to check for membership
 * @return true if state is active, false otherwise
 *
 * @note Thread-safety: Caller must protect activeStates with appropriate mutex
 */
template <typename StateType, typename StateGetter>
inline bool isStateActive(const std::vector<StateType> &activeStates, StateGetter getStateName,
                          const std::string &stateId) {
    // §scxml-5.9.1: In(stateId) returns true if stateId is in active state configuration
    for (const auto &state : activeStates) {
        if (getStateName(state) == stateId) {
            return true;
        }
    }
    return false;
}

}  // namespace SCE::InPredicateHelper

#endif  // SCE_CPP_COMMON_IN_PREDICATE_HELPER_H
