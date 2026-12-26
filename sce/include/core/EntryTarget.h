// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// One token of a target list, on its own: what `core/EntrySetHelper.h` computes
// an entry set from, and what a policy written by hand names its targets by.

#ifndef SCE_CPP_CORE_ENTRY_TARGET_H
#define SCE_CPP_CORE_ENTRY_TARGET_H

#include <utility>

namespace SCE::Core {

/**
 * @brief One token of a target list, as the document wrote it
 *
 * A transition's `target`, a state's initial transition, and a `<history>`
 * element's default transition all name either states or `<history>`
 * pseudo-states. A history is not a state — it is never in a configuration —
 * so the two kinds are kept apart rather than folded into one id: the entry
 * procedures dereference a history (to what it recorded, or to its default)
 * and add a state.
 */
template <typename State, typename History> class EntryTarget {
public:
    [[nodiscard]] static EntryTarget onState(State state) {
        return EntryTarget(std::move(state), History{}, false);
    }

    [[nodiscard]] static EntryTarget onHistory(History history) {
        return EntryTarget(State{}, std::move(history), true);
    }

    [[nodiscard]] bool isHistory() const noexcept {
        return isHistory_;
    }

    /// The state this token names. Meaningful only when `!isHistory()`.
    [[nodiscard]] const State &state() const & noexcept {
        return state_;
    }

    /// The `<history>` this token names. Meaningful only when `isHistory()`.
    [[nodiscard]] const History &history() const & noexcept {
        return history_;
    }

private:
    EntryTarget(State state, History history, bool isHistory)
        : state_(std::move(state)), history_(std::move(history)), isHistory_(isHistory) {}

    State state_;
    History history_;
    bool isHistory_;
};

}  // namespace SCE::Core

#endif  // SCE_CPP_CORE_ENTRY_TARGET_H
