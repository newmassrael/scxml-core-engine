// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#include "runtime/InterpreterDocument.h"

#include "common/LogToLogger.h"
#include "model/IStateNode.h"
#include "model/ITransitionNode.h"
#include "model/SCXMLModel.h"
#include "sce/engine/procedures.h"

#include <algorithm>
#include <cstddef>
#include <iterator>
#include <sstream>
#include <stdexcept>

namespace SCE {

namespace {

/// The most states, `<history>` elements and transitions the rows number, and
/// the longest target pool: every id, and every place in the pool, is below
/// `SCE_ENGINE_ABSENT` (`sce/engine/tables.h`).
constexpr std::size_t MOST_IDS = SCE_ENGINE_MAX_IDS;
/// The longest walk a workspace is sized for, a `uint16_t` count.
constexpr std::size_t LONGEST_WALK = 0xFFFFU;

void requireFits(std::size_t count, std::size_t most, const char *what) {
    if (count > most) {
        throw std::runtime_error(std::string("InterpreterDocument: the document has more ") + what +
                                 " than the engine's rows number");
    }
}

/// The kind a state row records: a `<state>` is compound when it has an
/// initial transition, which a `<state>` with child states always has.
sce_state_kind_t kindOf(Type type, bool hasInitial) {
    if (type == Type::PARALLEL) {
        return SCE_STATE_KIND_PARALLEL;
    }
    if (type == Type::FINAL) {
        return SCE_STATE_KIND_FINAL;
    }
    if (type == Type::COMPOUND && hasInitial) {
        return SCE_STATE_KIND_COMPOUND;
    }
    return SCE_STATE_KIND_ATOMIC;
}

std::vector<std::string> tokensOf(const std::string &text) {
    std::vector<std::string> tokens;
    std::istringstream in(text);
    std::string token;
    while (in >> token) {
        tokens.push_back(token);
    }
    return tokens;
}

bool isStateElement(Type type) {
    return type != Type::HISTORY && type != Type::INITIAL;
}

}  // namespace

InterpreterDocument::InterpreterDocument(const SCXMLModel &model) {
    // Document order is a pre-order walk of the whole document: every
    // top-level state in the order `<scxml>` holds them, each followed by its
    // subtree.
    int order = 0;
    for (const auto &topLevel : model.getTopLevelStates()) {
        indexSubtree(topLevel.get(), std::nullopt, order);
    }

    // Initial targets and history defaults may name any state or `<history>`
    // in the document, so they are read only once every id is known.
    for (auto &[id, entry] : states_) {
        if (entry.type == Type::COMPOUND) {
            entry.initial = defaultInitialOf(entry);
            if (entry.initial.empty()) {
                SCE_LOG_ERROR("InterpreterDocument: compound state '{}' names no initial state and has no child state",
                              id);
            }
        }
    }
    for (auto &[id, history] : histories_) {
        const auto &transitions = history.node->getTransitions();
        if (!transitions.empty() && !transitions.front()->getTargets().empty()) {
            history.defaults = targetsOf(transitions.front()->getTargets());
            continue;
        }
        // A `<history>` without a default transition has nothing to hand the
        // appendix when nothing was recorded; its parent's first child state
        // is the entry a document with no history would have made.
        SCE_LOG_ERROR("InterpreterDocument: <history> '{}' has no default transition", id);
        const auto parent = states_.find(history.parent);
        if (parent != states_.end() && !parent->second.children.empty()) {
            history.defaults = {Target::onState(parent->second.children.front())};
        }
    }

    const auto &written = model.getInitialStates();
    if (!written.empty()) {
        documentInitial_ = targetsOf(written);
    } else if (!model.getTopLevelStates().empty()) {
        documentInitial_ = {Target::onState(model.getTopLevelStates().front()->getId())};
    }

    buildRows();
}

void InterpreterDocument::buildRows() {
    const std::size_t stateCount = stateIds_.size();
    requireFits(stateCount, MOST_IDS, "states");

    // The `<history>` elements in the order of their ids, as the generator
    // numbers them.
    historyIds_.reserve(histories_.size());
    for (const auto &history : histories_) {
        historyIds_.push_back(history.first);
    }
    std::sort(historyIds_.begin(), historyIds_.end());
    requireFits(historyIds_.size(), MOST_IDS, "<history> elements");
    for (std::size_t number = 0; number < historyIds_.size(); ++number) {
        historyNumbers_[historyIds_[number]] = static_cast<sce_history_id_t>(number);
    }

    // Every written transition, by source in document order, then one initial
    // transition for each compound state, one default transition for each
    // `<history>`, and the document's own initial transition.
    firstWritten_.assign(stateCount + 1U, 0U);
    std::size_t written = 0;
    std::size_t compound = 0;
    for (std::size_t number = 0; number < stateCount; ++number) {
        const StateEntry &entry = states_.at(stateIds_[number]);
        firstWritten_[number] = static_cast<sce_transition_id_t>(std::min(written, MOST_IDS));
        written += entry.node->getTransitions().size();
        if (kindOf(entry.type, !entry.initial.empty()) == SCE_STATE_KIND_COMPOUND) {
            ++compound;
        }
    }
    requireFits(written + compound + historyIds_.size() + 1U, MOST_IDS, "transitions");
    firstWritten_[stateCount] = static_cast<sce_transition_id_t>(written);

    transitionRows_.reserve(written + compound + historyIds_.size() + 1U);
    for (std::size_t number = 0; number < stateCount; ++number) {
        const StateEntry &entry = states_.at(stateIds_[number]);
        for (const auto &transition : entry.node->getTransitions()) {
            transitionRows_.push_back(SCE_TRANSITION_ROW(number, rowTargets(targetsOf(transition->getTargets())),
                                                         transition->isInternal() ? 1U : 0U,
                                                         transition->getActionNodes().empty() ? 0U : 1U));
        }
    }

    // The states, each with its initial transition when it is compound.
    std::vector<std::uint16_t> lastDescendant(stateCount);
    for (std::size_t number = 0; number < stateCount; ++number) {
        lastDescendant[number] = static_cast<std::uint16_t>(number);
    }
    // Every child is numbered above its parent, so a walk from the last state
    // back meets each child before its parent.
    for (std::size_t number = stateCount; number-- > 0;) {
        const StateEntry &entry = states_.at(stateIds_[number]);
        if (entry.parent.has_value()) {
            const std::size_t parent = stateNumber(*entry.parent);
            lastDescendant[parent] = std::max(lastDescendant[parent], lastDescendant[number]);
        }
    }
    stateRows_.reserve(stateCount);
    bool hasParallel = false;
    for (std::size_t number = 0; number < stateCount; ++number) {
        const StateEntry &entry = states_.at(stateIds_[number]);
        const sce_state_kind_t kind = kindOf(entry.type, !entry.initial.empty());
        hasParallel = hasParallel || kind == SCE_STATE_KIND_PARALLEL;
        std::uint16_t initial = SCE_ENGINE_ABSENT;
        if (kind == SCE_STATE_KIND_COMPOUND) {
            initial = static_cast<std::uint16_t>(transitionRows_.size());
            const auto initialTransition = entry.node->getInitialTransition();
            const bool hasContent = initialTransition && !initialTransition->getActionNodes().empty();
            transitionRows_.push_back(SCE_TRANSITION_ROW(number, rowTargets(entry.initial), 0U, hasContent ? 1U : 0U));
        }
        const std::uint16_t parent =
            entry.parent.has_value() ? static_cast<std::uint16_t>(stateNumber(*entry.parent)) : SCE_ENGINE_ABSENT;
        stateRows_.push_back(SCE_STATE_ROW(parent, kind, lastDescendant[number], initial));
    }

    // One default transition for each `<history>`.
    historyRows_.reserve(historyIds_.size());
    std::vector<State> historyParents;
    for (const History &id : historyIds_) {
        const HistoryEntry &history = histories_.at(id);
        const sce_state_id_t parent = stateNumber(history.parent);
        if (parent == SCE_ENGINE_ABSENT) {
            throw std::runtime_error("InterpreterDocument: <history> '" + id + "' has no parent state");
        }
        const auto &transitions = history.node->getTransitions();
        const bool hasContent = !transitions.empty() && !transitions.front()->getActionNodes().empty();
        const auto defaultTransition = static_cast<std::uint16_t>(transitionRows_.size());
        transitionRows_.push_back(SCE_TRANSITION_ROW(parent, rowTargets(history.defaults), 0U, hasContent ? 1U : 0U));
        historyRows_.push_back(SCE_HISTORY_ROW(parent, defaultTransition, history.node->isDeepHistory() ? 1U : 0U));
        if (std::find(historyParents.begin(), historyParents.end(), history.parent) == historyParents.end()) {
            historyParents.push_back(history.parent);
        }
    }

    // The document's own initial transition, last.
    const auto documentInitial = static_cast<sce_transition_id_t>(transitionRows_.size());
    transitionRows_.push_back(SCE_TRANSITION_ROW(SCE_ENGINE_ABSENT, rowTargets(documentInitial_), 0U, 0U));

    tables_.states = stateRows_.data();
    tables_.histories = historyRows_.empty() ? nullptr : historyRows_.data();
    tables_.transitions = transitionRows_.data();
    tables_.targets = targetPool_.empty() ? nullptr : targetPool_.data();
    tables_.state_count = static_cast<std::uint16_t>(stateCount);
    tables_.history_count = static_cast<std::uint16_t>(historyRows_.size());
    tables_.transition_count = static_cast<std::uint16_t>(transitionRows_.size());
    tables_.initial = documentInitial;
    // The Interpreter names its events by their names, and asks for its
    // selection itself: the one event number the procedures compare with is
    // the null event's, which the eventless selection is asked with.
    tables_.null_event = 0U;
    tables_.walk = &::SCE::Engine::sce_engine_general_walk;
    tables_.entry_rows = nullptr;
    tables_.entry_paths = nullptr;
    tables_.history = historyRows_.empty() ? nullptr : &::SCE::Engine::sce_engine_history;
    tables_.parallel = hasParallel ? &::SCE::Engine::sce_engine_parallel : nullptr;
    tables_.selection = nullptr;
    tables_.candidates = nullptr;

    // The bounds, as the generator's `MicrostepBounds` computes them: at most
    // one transition for each atomic state of a configuration, of which there
    // are no more than the states with no child state; a level of the
    // entry walk for each level of the tree, of three steps where a
    // `<parallel>` can be entered and two elsewhere, one more for each
    // `<history>` and three of headroom; and a history default content for each
    // state that has a `<history>`.
    std::size_t leaves = 0;
    std::size_t depth = 1;
    std::vector<std::size_t> depthOf(stateCount, 1U);
    for (std::size_t number = 0; number < stateCount; ++number) {
        const sce_state_row_t &row = stateRows_[number];
        if (row.parent != SCE_ENGINE_ABSENT) {
            depthOf[number] = depthOf[row.parent] + 1U;
        }
        depth = std::max(depth, depthOf[number]);
        if (lastDescendant[number] == number) {
            ++leaves;
        }
    }
    for (const History &id : historyIds_) {
        depth = std::max(depth, depthOf[stateNumber(histories_.at(id).parent)] + 1U);
    }
    const std::size_t stepsALevel = hasParallel ? 3U : 2U;
    const std::size_t walk = stepsALevel * depth + historyIds_.size() + 3U;
    requireFits(walk, LONGEST_WALK, "levels to walk");
    selectionCapacity_ = static_cast<std::uint16_t>(std::max<std::size_t>(leaves, 1U));
    walkCapacity_ = static_cast<std::uint16_t>(walk);
    historyDefaultsCapacity_ = static_cast<std::uint16_t>(std::max<std::size_t>(historyParents.size(), 1U));
}

sce_target_t InterpreterDocument::rowTargets(const std::vector<Target> &targets) {
    const auto rowTarget = [this](const Target &target) -> sce_target_t {
        if (target.isHistory()) {
            const sce_history_id_t history = historyNumber(target.history());
            if (history == SCE_ENGINE_ABSENT) {
                throw std::runtime_error("InterpreterDocument: a target names <history> '" + target.history() +
                                         "', which the document does not have");
            }
            return SCE_TARGET_HISTORY(history);
        }
        const sce_state_id_t state = stateNumber(target.state());
        if (state == SCE_ENGINE_ABSENT) {
            throw std::runtime_error("InterpreterDocument: a target names '" + target.state() +
                                     "', which is neither a state nor a <history> of the document");
        }
        return SCE_TARGET_STATE(state);
    };
    if (targets.empty()) {
        return SCE_TARGET_NONE;
    }
    if (targets.size() == 1U) {
        return rowTarget(targets.front());
    }
    // A list: its length in the pool, followed by its targets.
    const std::size_t position = targetPool_.size();
    requireFits(position + targets.size() + 1U, MOST_IDS, "targets listed");
    targetPool_.push_back(SCE_TARGET_COUNT(targets.size()));
    for (const Target &target : targets) {
        targetPool_.push_back(rowTarget(target));
    }
    return SCE_TARGET_LIST(position);
}

sce_state_id_t InterpreterDocument::stateNumber(const State &state) const {
    const auto it = states_.find(state);
    return it == states_.end() ? SCE_ENGINE_ABSENT : static_cast<sce_state_id_t>(it->second.order);
}

const InterpreterDocument::State &InterpreterDocument::stateAt(sce_state_id_t number) const {
    return stateIds_.at(number);
}

sce_history_id_t InterpreterDocument::historyNumber(const History &history) const {
    const auto it = historyNumbers_.find(history);
    return it == historyNumbers_.end() ? SCE_ENGINE_ABSENT : it->second;
}

const InterpreterDocument::History &InterpreterDocument::historyAt(sce_history_id_t number) const {
    return historyIds_.at(number);
}

sce_transition_id_t InterpreterDocument::writtenTransition(const State &source, int index) const {
    const sce_state_id_t number = stateNumber(source);
    if (number == SCE_ENGINE_ABSENT || index < 0) {
        return SCE_ENGINE_ABSENT;
    }
    const std::size_t id = static_cast<std::size_t>(firstWritten_[number]) + static_cast<std::size_t>(index);
    if (id >= firstWritten_[static_cast<std::size_t>(number) + 1U]) {
        return SCE_ENGINE_ABSENT;
    }
    return static_cast<sce_transition_id_t>(id);
}

std::optional<InterpreterDocument::Transition>
InterpreterDocument::writtenTransitionAt(sce_transition_id_t transition) const {
    if (transition >= firstWritten_.back()) {
        return std::nullopt;
    }
    // The last state whose first written transition is at or before it: the
    // states with none share their successor's first.
    const auto after = std::upper_bound(firstWritten_.begin(), firstWritten_.end() - 1, transition);
    const auto number = static_cast<std::size_t>(std::distance(firstWritten_.begin(), after) - 1);
    const StateEntry &entry = states_.at(stateIds_[number]);
    const auto index = static_cast<std::size_t>(transition - firstWritten_[number]);
    const auto &node = entry.node->getTransitions().at(index);
    Transition written;
    written.source = stateIds_[number];
    written.targets = targetsOf(node->getTargets());
    written.transitionIndex = static_cast<int>(index);
    written.hasActions = !node->getActionNodes().empty();
    written.isInternal = node->isInternal();
    return written;
}

void InterpreterDocument::indexSubtree(IStateNode *node, const std::optional<State> &parent, int &order) {
    if (node == nullptr) {
        return;
    }
    const std::string &id = node->getId();
    if (node->getType() == Type::HISTORY) {
        HistoryEntry history;
        history.node = node;
        history.parent = parent.value_or(std::string{});
        histories_[id] = std::move(history);
        return;
    }
    if (!isStateElement(node->getType())) {
        return;
    }

    StateEntry entry;
    entry.node = node;
    entry.parent = parent;
    entry.type = node->getType();
    entry.order = order++;
    stateIds_.push_back(id);
    for (const auto &child : node->getChildren()) {
        if (child && isStateElement(child->getType())) {
            entry.children.push_back(child->getId());
        }
    }
    states_[id] = std::move(entry);

    for (const auto &child : node->getChildren()) {
        indexSubtree(child.get(), id, order);
    }
}

std::vector<InterpreterDocument::Target> InterpreterDocument::defaultInitialOf(const StateEntry &entry) const {
    // §scxml-3.3: the `<initial>` element's transition, else the `initial`
    // attribute, else the first child state in document order — a state, so
    // never a `<history>` that happens to come first.
    const auto initialTransition = entry.node->getInitialTransition();
    if (initialTransition && !initialTransition->getTargets().empty()) {
        return targetsOf(initialTransition->getTargets());
    }
    const auto written = tokensOf(entry.node->getInitialState());
    if (!written.empty()) {
        return targetsOf(written);
    }
    if (!entry.children.empty()) {
        return {Target::onState(entry.children.front())};
    }
    return {};
}

std::optional<InterpreterDocument::State> InterpreterDocument::parentOf(const State &state) const {
    const auto it = states_.find(state);
    return it == states_.end() ? std::nullopt : it->second.parent;
}

bool InterpreterDocument::isCompound(const State &state) const {
    const auto it = states_.find(state);
    return it != states_.end() && it->second.type == Type::COMPOUND;
}

bool InterpreterDocument::isParallel(const State &state) const {
    const auto it = states_.find(state);
    return it != states_.end() && it->second.type == Type::PARALLEL;
}

InterpreterDocument::State InterpreterDocument::historyParent(const History &history) const {
    const auto it = histories_.find(history);
    return it == histories_.end() ? State{} : it->second.parent;
}

std::vector<InterpreterDocument::Target> InterpreterDocument::historyDefaultTargets(const History &history) const {
    const auto it = histories_.find(history);
    return it == histories_.end() ? std::vector<Target>{} : it->second.defaults;
}

bool InterpreterDocument::isHistory(const std::string &id) const {
    return histories_.find(id) != histories_.end();
}

std::vector<InterpreterDocument::Target> InterpreterDocument::targetsOf(const std::vector<std::string> &ids) const {
    std::vector<Target> targets;
    targets.reserve(ids.size());
    for (const auto &id : ids) {
        targets.push_back(isHistory(id) ? Target::onHistory(id) : Target::onState(id));
    }
    return targets;
}

const std::vector<InterpreterDocument::Target> &InterpreterDocument::documentInitialTargets() const {
    return documentInitial_;
}

IStateNode *InterpreterDocument::nodeOf(const std::string &id) const {
    if (const auto state = states_.find(id); state != states_.end()) {
        return state->second.node;
    }
    if (const auto history = histories_.find(id); history != histories_.end()) {
        return history->second.node;
    }
    return nullptr;
}

}  // namespace SCE
