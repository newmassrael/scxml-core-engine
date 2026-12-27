// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a transition names, as the C++ engines hand it on: a transition a
// selection enabled, and the states its target list stands for. One target of
// the list, a state or a `<history>`, is `core/EntryTarget.h`'s.
//
// What a microstep enters is not here. Both C++ engines run the one engine's
// procedures (sce/engine/procedures.h, docs/adr/0242), whose general walk is
// Appendix D's computeEntrySet with the procedures it calls. The Interpreter
// asks this file for the one question it answers besides: it describes a
// transition by the states it exits, whose domain is asked of the states its
// targets stand for.

#ifndef SCE_CPP_CORE_ENTRY_SET_HELPER_H
#define SCE_CPP_CORE_ENTRY_SET_HELPER_H

#include "core/EntryTarget.h"

#include <algorithm>
#include <optional>
#include <vector>

namespace SCE::Core {

/**
 * @brief A transition selection enabled: one member of Appendix D's
 *        `enabledTransitions`
 *
 * What the microstep reads of it — its source, its target list as written,
 * whether it is internal — plus the index its source state knows it by, so
 * the policy that owns its executable content can run it. A transition with
 * no targets exits and enters nothing and only runs its content.
 */
template <typename State, typename History> struct EnabledTransition {
    State source{};
    std::vector<EntryTarget<State, History>> targets;
    int transitionIndex = 0;
    bool hasActions = false;
    bool isInternal = false;

    [[nodiscard]] bool isTargetless() const noexcept {
        return targets.empty();
    }
};

/**
 * @brief The states a target list stands for
 *
 * `Doc` answers for the histories of one run. It must provide:
 *
 * ```
 * using State = ...;    // a state identifier
 * using History = ...;  // a <history> identifier
 * std::optional<std::vector<State>> historyValue(const History &) const;
 *     // what the history recorded; nullopt (or empty) before its parent
 *     // was ever exited
 * std::vector<EntryTarget<State, History>> historyDefaultTargets(const History &) const;
 * ```
 *
 * A document whose `<history>` defaults name one another in a cycle must be
 * refused before this runs: dereferencing them never reaches a state.
 */
struct EntrySetAlgorithms {
    template <typename Doc> using Target = EntryTarget<typename Doc::State, typename Doc::History>;

    /**
     * @brief Appendix D's getEffectiveTargetStates, over a target list
     *
     * @return The states the list stands for, histories dereferenced, each
     *         state once and in the order first named
     */
    template <typename Doc>
    [[nodiscard]] static std::vector<typename Doc::State>
    getEffectiveTargetStates(const std::vector<Target<Doc>> &targets, const Doc &doc) {
        std::vector<typename Doc::State> effective;
        for (const auto &target : targets) {
            // §scxml-D-getEffectiveTargetStates: a history stands for the
            // configuration it recorded, and before its parent was ever
            // exited for the targets of its default transition — which may
            // name histories themselves, hence the recursion.
            if (!target.isHistory()) {
                addOnce(effective, target.state());
                continue;
            }
            const auto recorded = doc.historyValue(target.history());
            if (recorded.has_value() && !recorded->empty()) {
                for (const auto &state : *recorded) {
                    addOnce(effective, state);
                }
            } else {
                for (const auto &state : getEffectiveTargetStates(doc.historyDefaultTargets(target.history()), doc)) {
                    addOnce(effective, state);
                }
            }
        }
        return effective;
    }

private:
    template <typename State> static void addOnce(std::vector<State> &set, const State &state) {
        if (std::find(set.begin(), set.end(), state) == set.end()) {
            set.push_back(state);
        }
    }
};

}  // namespace SCE::Core

#endif  // SCE_CPP_CORE_ENTRY_SET_HELPER_H
