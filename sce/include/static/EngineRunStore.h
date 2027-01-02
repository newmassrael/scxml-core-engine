// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a C++ machine holds for the one engine it runs on (docs/adr/0242, the
// amendment of 2026-12-21; sce/engine/engine.h): its run store, which the
// engine's procedures read and write themselves, and the workspace one call of
// the engine works in. The C11 machine of the same document holds the same two
// (c/microstep.jinja2), sized by the same bounds; these are their C++ form,
// sized by the document at compile time, so a machine allocates nothing to run.

#ifndef SCE_CPP_STATIC_ENGINE_RUN_STORE_H
#define SCE_CPP_STATIC_ENGINE_RUN_STORE_H

#include "sce/engine/procedures.h"
#include "sce/forge/inline_list.h"
#include "sce/forge/span.h"

#include <array>
#include <cstddef>
#include <cstdint>
#include <optional>

namespace SCE::Static {

/**
 * @brief A machine's configuration and the records of its histories, as the
 *        one engine reads and writes them (`sce_run_store_t`)
 *
 * The configuration is one bit for each state, by its id, which is its
 * position in document order; each `<history>` has a record of the same shape,
 * by its id, and a flag that says whether its parent was ever exited. The
 * engine's procedures add a state as they enter it and remove it as they exit
 * it, and record a history as its parent exits, so this holds no rule of its
 * own: it is the store, and the readings a host or a save asks of it. A reading
 * answers a list held in place, with room for every state of the document
 * (docs/adr/0086, section 16.12), and a list to stand on is read through a
 * view, so no call of this allocates.
 *
 * @tparam StateCount   the document's states
 * @tparam HistoryCount the document's `<history>` elements
 */
template <std::size_t StateCount, std::size_t HistoryCount> class EngineRunStore {
public:
    /// The words one set of states takes.
    static constexpr std::uint16_t WORDS = static_cast<std::uint16_t>(::SCE::Engine::sce_state_words(StateCount));

    /// States of the document, each at most once: `State` is its enumeration.
    template <typename State> using States = ::SCE::Forge::InlineList<State, StateCount>;

    /// The store as the engine's procedures are handed it.
    ::SCE::Engine::sce_run_store_t view() noexcept {
        ::SCE::Engine::sce_run_store_t store{};
        store.configuration = configuration_.data();
        if constexpr (HistoryCount > 0U) {
            store.records = records_.data();
            store.recorded = recorded_.data();
        } else {
            store.records = nullptr;
            store.recorded = nullptr;
        }
        store.words = WORDS;
        return store;
    }

    /// Whether the state of id `state` is in the configuration.
    bool contains(::SCE::Engine::sce_state_id_t state) const noexcept {
        return ::SCE::Engine::sce_set_contains(configuration_.data(), state);
    }

    /// Whether `state`, of the document whose rows are `tables`, is in a final
    /// state: Appendix D's isInFinalState over the configuration, as the
    /// engine's own procedure answers it for every machine.
    bool isInFinalState(const ::SCE::Engine::sce_document_tables_t &tables,
                        ::SCE::Engine::sce_state_id_t state) const noexcept {
        return ::SCE::Engine::sce_engine_is_in_final_state(&tables, state, configuration_.data());
    }

    /// The configuration, in document order.
    template <typename State> States<State> states() const noexcept {
        return members<State>(configuration_.data());
    }

    /// Stand on exactly `configuration`, which the caller has judged a
    /// configuration of the document: a run resumed where an earlier one was.
    template <typename State> void enter(::SCE::Forge::Span<const State> configuration) noexcept {
        ::SCE::Engine::sce_set_clear(configuration_.data(), WORDS);
        for (const State state : configuration) {
            ::SCE::Engine::sce_set_add(configuration_.data(), static_cast<::SCE::Engine::sce_state_id_t>(state));
        }
    }

    /// What the `<history>` of id `history` recorded, in document order; none
    /// before its parent was ever exited.
    template <typename State>
    std::optional<States<State>> record(::SCE::Engine::sce_history_id_t history) const noexcept {
        if constexpr (HistoryCount > 0U) {
            if (!recorded_[history]) {
                return std::nullopt;
            }
            return members<State>(records_.data() + recordAt(history));
        } else {
            static_cast<void>(history);
            return std::nullopt;
        }
    }

    /// Set what the `<history>` of id `history` recorded, as a restore does.
    template <typename State>
    void setRecord(::SCE::Engine::sce_history_id_t history, ::SCE::Forge::Span<const State> listed) noexcept {
        if constexpr (HistoryCount > 0U) {
            ::SCE::Engine::sce_state_word_t *const words = records_.data() + recordAt(history);
            ::SCE::Engine::sce_set_clear(words, WORDS);
            for (const State state : listed) {
                ::SCE::Engine::sce_set_add(words, static_cast<::SCE::Engine::sce_state_id_t>(state));
            }
            recorded_[history] = true;
        } else {
            static_cast<void>(history);
            static_cast<void>(listed);
        }
    }

    /// Nothing active and nothing recorded: the store of a run that has not
    /// started, which Appendix D's interpret begins from.
    void clear() noexcept {
        configuration_.fill(0U);
        records_.fill(0U);
        recorded_.fill(false);
    }

private:
    static std::size_t recordAt(::SCE::Engine::sce_history_id_t history) noexcept {
        return static_cast<std::size_t>(history) * WORDS;
    }

    /// The states of `set`, ascending, which is document order.
    template <typename State> static States<State> members(const ::SCE::Engine::sce_state_word_t *set) noexcept {
        States<State> found;
        for (std::size_t id = 0U; id < StateCount; ++id) {
            if (::SCE::Engine::sce_set_contains(set, static_cast<::SCE::Engine::sce_state_id_t>(id))) {
                // Each state is met once, and there is room for every one.
                [[maybe_unused]] const bool pushed = found.push(static_cast<State>(id));
            }
        }
        return found;
    }

    std::array<::SCE::Engine::sce_state_word_t, WORDS> configuration_{};
    std::array<::SCE::Engine::sce_state_word_t, static_cast<std::size_t>(WORDS) * HistoryCount> records_{};
    std::array<bool, HistoryCount> recorded_{};
};

/**
 * @brief The buffers one call of the engine works in (`sce_workspace_t`)
 *
 * `SCE_ENGINE_STATE_SETS` sets of states, the walk stack of the entry
 * procedures and the history default contents a microstep owes, each sized by
 * the document (the generator's `MicrostepBounds`). A call holds nothing in
 * them past its return, so each call declares its own.
 *
 * @tparam Words           the words one set of states takes
 * @tparam Walk            the steps of the deepest entry walk
 * @tparam HistoryDefaults the most history default contents one microstep owes
 */
template <std::size_t Words, std::size_t Walk, std::size_t HistoryDefaults> class EngineWorkspace {
public:
    /// The workspace as the engine's procedures are handed it.
    ::SCE::Engine::sce_workspace_t view() noexcept {
        ::SCE::Engine::sce_workspace_t workspace{};
        workspace.sets = sets_.data();
        workspace.walk = walk_.data();
        workspace.history_defaults = historyDefaults_.data();
        workspace.walk_capacity = static_cast<std::uint16_t>(Walk);
        workspace.history_defaults_capacity = static_cast<std::uint16_t>(HistoryDefaults);
        return workspace;
    }

private:
    std::array<::SCE::Engine::sce_state_word_t, static_cast<std::size_t>(SCE_ENGINE_STATE_SETS) * Words> sets_{};
    std::array<::SCE::Engine::sce_walk_step_t, Walk> walk_{};
    std::array<::SCE::Engine::sce_history_default_t, HistoryDefaults> historyDefaults_{};
};

}  // namespace SCE::Static

#endif  // SCE_CPP_STATIC_ENGINE_RUN_STORE_H
