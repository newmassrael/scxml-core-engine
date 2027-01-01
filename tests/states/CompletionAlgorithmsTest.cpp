// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// W3C SCXML Appendix D — isInFinalState, the predicate every done.state
// decision about a `<parallel>` asks.
//
// The appendix defines it recursively: a compound state is in a final state
// when one of its `<final>` children is active, a `<parallel>` when EVERY one
// of its child states is, and nothing else ever is. The helper both C++
// engines once reached asked each region of a `<parallel>` for an active
// `<final>` child instead. That is the compound case applied to every region,
// and a region that is itself a `<parallel>` has no `<final>` child to find — so
// a `<parallel>` holding one could never complete, however far its regions got.
//
// The rule is one procedure now, the engine's
// (backends/c/runtime/include/sce/engine/procedures_final_state.h), which every
// C11 machine, every generated C++ machine and the Interpreter run over a
// document's rows. It is asked here in its C++ reading, as a generated machine
// asks it: of the run store its policy holds.

#include "static/EngineRunStore.h"
#include "gtest/gtest.h"

#include <array>
#include <cstddef>
#include <cstdint>
#include <vector>

namespace SCE {
namespace {

// The rows and the types of the one engine, which stand in `SCE::Engine`.
using Engine::sce_document_tables_t;
using Engine::SCE_ENGINE_ABSENT;
using Engine::sce_event_id_t;
using Engine::sce_state_id_t;
using Engine::SCE_STATE_KIND_ATOMIC;
using Engine::SCE_STATE_KIND_COMPOUND;
using Engine::SCE_STATE_KIND_FINAL;
using Engine::SCE_STATE_KIND_PARALLEL;
using Engine::SCE_STATE_ROW;
using Engine::sce_state_row_t;
using Engine::SCE_TARGET_STATE;
using Engine::sce_transition_id_t;
using Engine::SCE_TRANSITION_ROW;
using Engine::sce_transition_row_t;

// run (parallel)
//   form > filling, formDone (final)
//   checks (parallel)
//     left  > leftPending,  leftDone (final)
//     right > rightPending, rightDone (final)
//
// `checks` is the region the old helper could never count: a `<parallel>`
// among the regions of a `<parallel>`. Each state's enumerator is its position
// in document order, which is its id in the rows.
enum class S : std::uint16_t {
    Run,
    Form,
    Filling,
    FormDone,
    Checks,
    Left,
    LeftPending,
    LeftDone,
    Right,
    RightPending,
    RightDone,
};

constexpr std::size_t kStateCount = 11;

constexpr std::array<sce_state_row_t, kStateCount> kStates{{
    SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_PARALLEL, 10U, SCE_ENGINE_ABSENT), /* run */
    SCE_STATE_ROW(0U, SCE_STATE_KIND_COMPOUND, 3U, 0U),                                /* form */
    SCE_STATE_ROW(1U, SCE_STATE_KIND_ATOMIC, 2U, SCE_ENGINE_ABSENT),                   /* filling */
    SCE_STATE_ROW(1U, SCE_STATE_KIND_FINAL, 3U, SCE_ENGINE_ABSENT),                    /* formDone */
    SCE_STATE_ROW(0U, SCE_STATE_KIND_PARALLEL, 10U, SCE_ENGINE_ABSENT),                /* checks */
    SCE_STATE_ROW(4U, SCE_STATE_KIND_COMPOUND, 7U, 1U),                                /* left */
    SCE_STATE_ROW(5U, SCE_STATE_KIND_ATOMIC, 6U, SCE_ENGINE_ABSENT),                   /* leftPending */
    SCE_STATE_ROW(5U, SCE_STATE_KIND_FINAL, 7U, SCE_ENGINE_ABSENT),                    /* leftDone */
    SCE_STATE_ROW(4U, SCE_STATE_KIND_COMPOUND, 10U, 2U),                               /* right */
    SCE_STATE_ROW(8U, SCE_STATE_KIND_ATOMIC, 9U, SCE_ENGINE_ABSENT),                   /* rightPending */
    SCE_STATE_ROW(8U, SCE_STATE_KIND_FINAL, 10U, SCE_ENGINE_ABSENT),                   /* rightDone */
}};

// The initial transitions of form, left and right, and the document's own.
constexpr std::array<sce_transition_row_t, 4> kTransitions{{
    SCE_TRANSITION_ROW(1U, SCE_TARGET_STATE(2U), 0U, 0U),
    SCE_TRANSITION_ROW(5U, SCE_TARGET_STATE(6U), 0U, 0U),
    SCE_TRANSITION_ROW(8U, SCE_TARGET_STATE(9U), 0U, 0U),
    SCE_TRANSITION_ROW(SCE_ENGINE_ABSENT, SCE_TARGET_STATE(0U), 0U, 0U),
}};

constexpr sce_document_tables_t kTables = {
    kStates.data(),
    nullptr,
    kTransitions.data(),
    nullptr,
    static_cast<std::uint16_t>(kStateCount),
    static_cast<std::uint16_t>(0U),
    static_cast<std::uint16_t>(kTransitions.size()),
    static_cast<sce_transition_id_t>(3U),
    static_cast<sce_event_id_t>(0U),
    &::SCE::Engine::sce_engine_general_walk,
    nullptr,
    nullptr,
    nullptr,
    &::SCE::Engine::sce_engine_parallel,
    nullptr,
    nullptr,
};

bool inFinal(S state, const std::vector<S> &configuration) {
    Static::EngineRunStore<kStateCount, 0> run;
    run.enter<S>(configuration);
    return run.isInFinalState(kTables, static_cast<sce_state_id_t>(state));
}

}  // namespace

TEST(IsInFinalState, ACompoundStateIsWhenAFinalChildIsActive) {
    EXPECT_TRUE(inFinal(S::Form,
                        {S::Run, S::Form, S::FormDone, S::Checks, S::Left, S::LeftPending, S::Right, S::RightPending}));
    EXPECT_FALSE(
        inFinal(S::Form, {S::Run, S::Form, S::Filling, S::Checks, S::Left, S::LeftPending, S::Right, S::RightPending}));
}

TEST(IsInFinalState, AParallelIsOnlyWhenEveryRegionIs) {
    EXPECT_TRUE(inFinal(S::Checks, {S::Checks, S::Left, S::LeftDone, S::Right, S::RightDone}));
    EXPECT_FALSE(inFinal(S::Checks, {S::Checks, S::Left, S::LeftDone, S::Right, S::RightPending}))
        << "one region still pending leaves the <parallel> short of final";
}

TEST(IsInFinalState, AParallelRegionOfAParallelCounts) {
    EXPECT_TRUE(
        inFinal(S::Run, {S::Run, S::Form, S::FormDone, S::Checks, S::Left, S::LeftDone, S::Right, S::RightDone}))
        << "`checks` has no <final> child of its own; it is final because both of its regions are";
    EXPECT_FALSE(
        inFinal(S::Run, {S::Run, S::Form, S::FormDone, S::Checks, S::Left, S::LeftDone, S::Right, S::RightPending}));
    EXPECT_FALSE(
        inFinal(S::Run, {S::Run, S::Form, S::Filling, S::Checks, S::Left, S::LeftDone, S::Right, S::RightDone}));
}

TEST(IsInFinalState, NeitherAnAtomicStateNorAFinalElementEverIs) {
    const std::vector<S> configuration = {S::Run,  S::Form,        S::FormDone, S::Checks,
                                          S::Left, S::LeftPending, S::Right,    S::RightPending};
    EXPECT_FALSE(inFinal(S::LeftPending, configuration)) << "an atomic state has no <final> child to be active";
    EXPECT_FALSE(inFinal(S::FormDone, configuration))
        << "being a <final> element is not being IN a final state — the predicate asks about children";
}

}  // namespace SCE
