// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A parsed document as W3C SCXML Appendix D reads it, for the Interpreter.
//
// The Interpreter runs the one engine's procedures (sce/engine/procedures.h)
// over the rows of its document, as a generated machine runs them over the
// rows it was generated with (docs/adr/0064, decision 8; docs/adr/0242, the
// amendment of 2026-12-21). This builds those rows from an `SCXMLModel`, once,
// when the model is loaded, and answers the few questions the Interpreter asks
// a document besides: a state's parent, a history's parent and default. It
// reads the model this way because the model's own accessors were built for
// other questions and answer these wrongly:
//
//  - `IStateNode::getChildren()` lists `<history>` pseudo-states among the
//    children; the appendix's child states are `<state>`, `<parallel>` and
//    `<final>` only.
//  - The model has no document order for states under a second top-level
//    state: the walk the Interpreter used started at the FIRST one.
//  - A `<history>`'s default was read as its first target, and a state's
//    default initial as its first child even when that child is a
//    `<history>`.
//
// Run-time state — the configuration, what a history recorded — is not here:
// it is the Interpreter's run store, which the engine's procedures write.

#pragma once

#include "core/EntrySetHelper.h"
#include "sce/engine/engine.h"
#include "sce/engine/tables.h"
#include "types.h"

#include <cstdint>
#include <optional>
#include <string>
#include <unordered_map>
#include <vector>

namespace SCE {

class IStateNode;
class SCXMLModel;

// The rows and the procedures of the one engine stand in `SCE::Engine`
// (docs/adr/0236, D1); the Interpreter names the ones it builds and reads.
using Engine::sce_behaviour_ops_t;
using Engine::sce_behaviour_t;
using Engine::sce_document_tables_t;
using Engine::SCE_ENGINE_ABSENT;
using Engine::sce_event_id_t;
using Engine::sce_history_default_t;
using Engine::sce_history_id_t;
using Engine::SCE_HISTORY_ROW;
using Engine::sce_history_row_t;
using Engine::sce_run_store_t;
using Engine::sce_state_id_t;
using Engine::SCE_STATE_KIND_ATOMIC;
using Engine::SCE_STATE_KIND_COMPOUND;
using Engine::SCE_STATE_KIND_FINAL;
using Engine::SCE_STATE_KIND_PARALLEL;
using Engine::sce_state_kind_t;
using Engine::SCE_STATE_ROW;
using Engine::sce_state_row_t;
using Engine::sce_state_word_t;
using Engine::sce_state_words;
using Engine::sce_tables_history_deep;
using Engine::SCE_TARGET_COUNT;
using Engine::SCE_TARGET_HISTORY;
using Engine::SCE_TARGET_LIST;
using Engine::SCE_TARGET_NONE;
using Engine::SCE_TARGET_STATE;
using Engine::sce_target_t;
using Engine::sce_transition_id_t;
using Engine::sce_transition_list_t;
using Engine::SCE_TRANSITION_ROW;
using Engine::sce_transition_row_t;
using Engine::sce_walk_step_t;
using Engine::sce_workspace_t;

class InterpreterDocument {
public:
    using State = std::string;
    using History = std::string;
    using Target = Core::EntryTarget<State, History>;
    using Transition = Core::EnabledTransition<State, History>;

    /// @throws std::runtime_error when the document outgrows the rows, or a
    ///         target names neither a state nor a `<history>` of it
    explicit InterpreterDocument(const SCXMLModel &model);

    // The rows point into this document's own storage.
    InterpreterDocument(const InterpreterDocument &) = delete;
    InterpreterDocument &operator=(const InterpreterDocument &) = delete;
    InterpreterDocument(InterpreterDocument &&) = delete;
    InterpreterDocument &operator=(InterpreterDocument &&) = delete;
    ~InterpreterDocument() = default;

    // ── The document as the one engine reads it ──────────────────────────
    //
    // The rows the generator's `DocumentTables::of` gives a generated machine,
    // in the same numbering: the states in document order; the `<history>`
    // elements in the order of their ids; the written transitions of each state
    // in document order, then one initial transition for each compound state,
    // one default transition for each `<history>`, and the document's own
    // initial transition last. The Interpreter answers the selection of a
    // state's transitions itself, so the rows carry no selection rows, and the
    // walk they name is the general one.

    const sce_document_tables_t &tables() const noexcept {
        return tables_;
    }

    /// The number the rows give `state`; `SCE_ENGINE_ABSENT` for an id that
    /// names no state.
    sce_state_id_t stateNumber(const State &state) const;
    const State &stateAt(sce_state_id_t number) const;
    /// The number the rows give `history`; `SCE_ENGINE_ABSENT` for an id
    /// that names no `<history>`.
    sce_history_id_t historyNumber(const History &history) const;
    const History &historyAt(sce_history_id_t number) const;
    /// The id of the transition `index` of `source` as written;
    /// `SCE_ENGINE_ABSENT` when it has no such transition.
    sce_transition_id_t writtenTransition(const State &source, int index) const;
    /// The written transition of id `transition`; none for a transition the
    /// document did not write (an initial or a default transition).
    std::optional<Transition> writtenTransitionAt(sce_transition_id_t transition) const;

    /// What one call of the engine works in, as the generator's
    /// `MicrostepBounds` sizes it for a generated machine: the most transitions
    /// one selection enables, the steps of the deepest entry walk, and the most
    /// history default contents one microstep owes.
    std::uint16_t selectionCapacity() const noexcept {
        return selectionCapacity_;
    }

    std::uint16_t walkCapacity() const noexcept {
        return walkCapacity_;
    }

    std::uint16_t historyDefaultsCapacity() const noexcept {
        return historyDefaultsCapacity_;
    }

    // ── What the Interpreter asks besides ────────────────────────────────
    //
    // The questions a transition's description asks of the tree, with
    // `EntrySetAlgorithms` and `ExitSetAlgorithms` (all but `historyValue`,
    // which is what the run recorded), and the ids the parsed nodes are found
    // by.

    std::optional<State> parentOf(const State &state) const;
    /// A `<state>` with child states. A `<parallel>` answers false: it is
    /// never a transition domain.
    bool isCompound(const State &state) const;
    bool isParallel(const State &state) const;
    State historyParent(const History &history) const;
    std::vector<Target> historyDefaultTargets(const History &history) const;
    bool isHistory(const std::string &id) const;
    /// A target list as the document wrote it: each token a state or a
    /// `<history>`, kept apart because a history is never in a configuration.
    std::vector<Target> targetsOf(const std::vector<std::string> &ids) const;
    /// The targets of the document's own initial transition: the `<scxml>`
    /// element's `initial` attribute, else its first child state.
    const std::vector<Target> &documentInitialTargets() const;
    /// The parsed node for a state or `<history>` id, null for an unknown id.
    IStateNode *nodeOf(const std::string &id) const;

private:
    struct StateEntry {
        IStateNode *node = nullptr;
        std::optional<State> parent;
        Type type = Type::ATOMIC;
        int order = 0;
        std::vector<State> children;
        std::vector<Target> initial;
    };

    struct HistoryEntry {
        IStateNode *node = nullptr;
        State parent;
        std::vector<Target> defaults;
    };

    void indexSubtree(IStateNode *node, const std::optional<State> &parent, int &order);
    std::vector<Target> defaultInitialOf(const StateEntry &entry) const;
    void buildRows();
    sce_target_t rowTargets(const std::vector<Target> &targets);

    std::unordered_map<State, StateEntry> states_;
    std::unordered_map<History, HistoryEntry> histories_;
    std::vector<Target> documentInitial_;

    // The rows, and the ids they number.
    std::vector<State> stateIds_;
    std::vector<History> historyIds_;
    std::unordered_map<History, sce_history_id_t> historyNumbers_;
    /// The id of each state's first written transition, by its number, and
    /// one past the last written transition at the end.
    std::vector<sce_transition_id_t> firstWritten_;
    std::vector<sce_state_row_t> stateRows_;
    std::vector<sce_history_row_t> historyRows_;
    std::vector<sce_transition_row_t> transitionRows_;
    std::vector<sce_target_t> targetPool_;
    sce_document_tables_t tables_{};
    std::uint16_t selectionCapacity_ = 1U;
    std::uint16_t walkCapacity_ = 1U;
    std::uint16_t historyDefaultsCapacity_ = 1U;
};

}  // namespace SCE
