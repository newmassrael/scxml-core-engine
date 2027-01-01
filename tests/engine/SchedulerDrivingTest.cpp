// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

/**
 * @brief A host driving with the wrong entry point is told, rather than left waiting
 *
 * §scxml-6.2's delayed `<send>` reaches the external queue only through
 * `StaticExecutionEngine::tick()`. `step()` runs a macrostep and never consults
 * the scheduler, so a host that only ever calls it gets no delayed event, no
 * error and no warning — measured 2026-08-18 in C++, Go and Python alike, each
 * of them sitting in its initial state after two seconds of the wrong loop and
 * finishing immediately under the right one.
 *
 * The generator has always known which machines are in that position; it said
 * so only on the generate manifest, which a consumer compiling generated
 * sources never reads. Generated policies now declare
 * `NEEDS_EVENT_SCHEDULER`, and the engine counts the macrosteps taken while
 * nothing polled the scheduler, so the mistake becomes something a program can
 * see.
 *
 * The policies here are hand-written rather than generated, and that is the
 * point of two of these cases: the constant is *detected*
 * (`NeedsEventSchedulerTrait`) rather than required by `BaseStatePolicyTrait`, so a
 * policy that predates it — the mesh worker harnesses, any consumer's own —
 * must keep compiling and must count nothing. A generated policy's spelling of
 * the same constant is measured on the codegen side, in
 * `sce-build/tests/tick_requirement_reaches_the_consumer.rs`, across all six
 * backends.
 */

#include <gtest/gtest.h>

#include "core/StatePolicyConcepts.h"
#include "static/StaticExecutionEngine.h"

#include <array>
#include <cstdint>

namespace {

enum class TinyState { Waiting, Done };
// `NONE` first, as every generated policy spells it: `Event()` is the event an
// eventless selection asks with, and it must not be `timeout`.
enum class TinyEvent { NONE, Timeout };
enum class TinyHistory {};

// The engine's names, which the rows below are written with.
using ::SCE::Engine::sce_document_tables_t;
using ::SCE::Engine::SCE_ENGINE_ABSENT;
using ::SCE::Engine::sce_event_id_t;
using ::SCE::Engine::sce_selection_rows_t;
using ::SCE::Engine::SCE_STATE_KIND_ATOMIC;
using ::SCE::Engine::SCE_STATE_KIND_FINAL;
using ::SCE::Engine::SCE_STATE_ROW;
using ::SCE::Engine::sce_state_row_t;
using ::SCE::Engine::SCE_TARGET_STATE;
using ::SCE::Engine::sce_transition_id_t;
using ::SCE::Engine::SCE_TRANSITION_ROW;
using ::SCE::Engine::sce_transition_row_t;

/// The shape every policy below shares: two states, one event, no actions.
struct TinyPolicyBase {
    using State = TinyState;
    using Event = TinyEvent;
    using History = TinyHistory;

    static constexpr bool HAS_PARALLEL_STATES = false;

    static constexpr State initialState() noexcept {
        return TinyState::Waiting;
    }

    static constexpr bool isFinalState(State s) noexcept {
        return s == TinyState::Done;
    }

    // ── the tree: two top-level atomic states ──
    static constexpr std::optional<State> getParent(State) noexcept {
        return std::nullopt;
    }

    static constexpr bool isCompoundState(State) noexcept {
        return false;
    }

    static constexpr bool isParallelState(State) noexcept {
        return false;
    }

    static constexpr int getDocumentOrder(State s) noexcept {
        return static_cast<int>(s);
    }

    // ── no <history> here, so this is never asked ──
    static State getHistoryParent(History) {
        return TinyState::Waiting;
    }

    static std::string getStateName(State s) {
        return s == TinyState::Done ? "done" : "waiting";
    }

    static std::string getEventName(Event) {
        return "timeout";
    }

    static std::optional<Event> getEventFromName(const std::string &name) {
        return name == "timeout" ? std::optional<Event>{TinyEvent::Timeout} : std::nullopt;
    }

    // §scxml-3.8 / 3.9: no document here has entry, exit or transition
    // content, so the engine's calls land on empty bodies.
    template <typename Engine> void bindCurrentEvent(Event, Engine &) {}

    template <typename Engine> void executeEntryActions(State, Engine &, bool) {}

    template <typename Engine> void executeExitActions(State, Engine &) {}

    template <typename Engine> void executeTransitionActions(State, int, Engine &) {}

    template <typename Engine> void executeHistoryDefaultContent(History, Engine &) {}

    // ── the document as the one engine reads it (sce/engine/tables.h) ──
    //
    // §scxml-3.12: `timeout` moves waiting to done; nothing else transitions.
    // What is under test is which entry point delivers that event, not the
    // transition itself. Two top-level states, waiting (0) and the <final> done
    // (1); transition 0 is waiting's on `timeout`, transition 1 the document's
    // initial transition into waiting.
    static constexpr std::array<sce_state_row_t, 2> ENGINE_STATES{{
        SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_ATOMIC, 0U, SCE_ENGINE_ABSENT),
        SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_FINAL, 1U, SCE_ENGINE_ABSENT),
    }};
    static constexpr std::array<sce_transition_row_t, 2> ENGINE_TRANSITIONS{{
        SCE_TRANSITION_ROW(0U, SCE_TARGET_STATE(1U), 0U, 0U),
        SCE_TRANSITION_ROW(SCE_ENGINE_ABSENT, SCE_TARGET_STATE(0U), 0U, 0U),
    }};
    // docs/adr/0127: waiting's written transitions are [0, 1), done has none;
    // transition 0 is enabled by the one list of events, `timeout` alone.
    static constexpr std::array<std::uint16_t, 3> ENGINE_FIRST_WRITTEN{{0U, 1U, 1U}};
    static constexpr std::array<std::uint16_t, 2> ENGINE_TRIGGERS{{0U, SCE_ENGINE_ABSENT}};
    static constexpr std::array<std::uint16_t, 2> ENGINE_TRIGGER_EVENTS{
        {1U, static_cast<sce_event_id_t>(TinyEvent::Timeout)}};
    static constexpr sce_selection_rows_t ENGINE_SELECTION = {
        ENGINE_FIRST_WRITTEN.data(),
        ENGINE_TRIGGERS.data(),
        ENGINE_TRIGGER_EVENTS.data(),
    };
    static constexpr sce_document_tables_t ENGINE_TABLES = {
        ENGINE_STATES.data(),
        nullptr,
        ENGINE_TRANSITIONS.data(),
        nullptr,
        static_cast<std::uint16_t>(2U),
        static_cast<std::uint16_t>(0U),
        static_cast<std::uint16_t>(2U),
        static_cast<sce_transition_id_t>(1U),
        static_cast<sce_event_id_t>(TinyEvent::NONE),
        &::SCE::Engine::sce_engine_general_walk,
        nullptr,
        nullptr,
        nullptr,
        nullptr,
        &ENGINE_SELECTION,
        nullptr,
    };
    static constexpr std::uint16_t ENGINE_MAX_SELECTED = 1U;
    static constexpr std::uint16_t ENGINE_MAX_WALK = 16U;
    static constexpr std::uint16_t ENGINE_MAX_HISTORY_DEFAULTS = 1U;

    // The configuration the engine's procedures write.
    using EngineRun = SCE::Static::EngineRunStore<2, 0>;
    EngineRun engineRun_;

    EngineRun &engineRun() noexcept {
        return engineRun_;
    }

    const EngineRun &engineRun() const noexcept {
        return engineRun_;
    }
};

/// What codegen emits for a document carrying a delayed `<send>`.
struct SchedulerDrivenPolicy : TinyPolicyBase {
    static constexpr bool NEEDS_EVENT_SCHEDULER = true;
};

/// What it emits for a document that carries none.
struct PlainPolicy : TinyPolicyBase {
    static constexpr bool NEEDS_EVENT_SCHEDULER = false;
};

/// A policy written before the constant existed, and while the engine still asked
/// a policy for the document's lists. It must still compile: the constant it does
/// not declare is read as "no requirement" rather than as a missing member, and
/// the lists nothing reads any more are a policy answering more than it is asked.
/// It names their type as it did then, with the engine's header alone.
struct LegacyPolicy : TinyPolicyBase {
    using EntryTargetT = SCE::Core::EntryTarget<State, History>;

    static std::vector<State> getChildStates(State) {
        return {};
    }

    static std::vector<EntryTargetT> getInitialTargets(State) {
        return {};
    }

    static std::vector<EntryTargetT> getDocumentInitialTargets() {
        return {EntryTargetT::onState(TinyState::Waiting)};
    }

    static std::vector<EntryTargetT> getHistoryDefaultTargets(History) {
        return {};
    }
};

using SchedulerDrivenEngine = SCE::Static::StaticExecutionEngine<SchedulerDrivenPolicy>;
using PlainEngine = SCE::Static::StaticExecutionEngine<PlainPolicy>;
using LegacyEngine = SCE::Static::StaticExecutionEngine<LegacyPolicy>;

// docs/adr/0086, section 16.12: a policy that answers no list of the document's is
// one the engine drives, and one that still answers them is not refused for it.
static_assert(SCE::Core::BaseStatePolicyTrait<PlainPolicy>::value, "a policy that answers no list is accepted");
static_assert(SCE::Core::BaseStatePolicyTrait<LegacyPolicy>::value, "a policy that answers more is accepted");

/// The detection reads the declared value, and reads its absence as `false`.
///
/// Asserted at run time rather than with `static_assert` on purpose. The
/// compile-time form is the stronger check and was written first — but a
/// mutation that breaks the trait then stops the tree compiling, which the
/// mutation harness can only report as INCONCLUSIVE ("the tests never ran"),
/// so the contract would have had no witness that a change to it goes red.
/// What stays compile-time is the part that has to: `LegacyEngine` below
/// instantiates the whole engine against a policy that declares nothing, so a
/// trait turned into a requirement fails the build regardless of this test.
TEST(SchedulerDriving, AbsentConstantReadsAsNoRequirement) {
    EXPECT_TRUE(SCE::Core::NeedsEventSchedulerTrait<SchedulerDrivenPolicy>::value)
        << "a policy that declares the requirement is read as declaring it";
    EXPECT_FALSE(SCE::Core::NeedsEventSchedulerTrait<PlainPolicy>::value)
        << "a policy that declares no requirement is read as declaring none";
    EXPECT_FALSE(SCE::Core::NeedsEventSchedulerTrait<LegacyPolicy>::value)
        << "a policy predating the constant compiles and counts as no requirement";
}

TEST(SchedulerDriving, StepsBeforeAnyTickAreCounted) {
    SchedulerDrivenEngine engine;
    EXPECT_EQ(engine.initialize(), std::nullopt);
    EXPECT_EQ(engine.unattendedSchedulerSteps(), 0u) << "nothing has been stepped yet";

    engine.step();
    engine.step();
    engine.step();

    EXPECT_EQ(engine.unattendedSchedulerSteps(), 3u)
        << "every macrostep taken before a tick on a scheduler-driven machine counts";
}

TEST(SchedulerDriving, AHostThatTicksIsNotAccused) {
    SchedulerDrivenEngine engine;
    EXPECT_EQ(engine.initialize(), std::nullopt);
    engine.step();
    ASSERT_EQ(engine.unattendedSchedulerSteps(), 1u);

    engine.tick();
    for (int i = 0; i < 10; ++i) {
        engine.step();
    }

    EXPECT_EQ(engine.unattendedSchedulerSteps(), 1u)
        << "tick is a superset of step, so mixing them is a legitimate driving loop; "
           "the count freezes at what happened before the first tick";
}

TEST(SchedulerDriving, AMachineWithNoDelayedSendIsNeverCounted) {
    PlainEngine engine;
    EXPECT_EQ(engine.initialize(), std::nullopt);
    for (int i = 0; i < 32; ++i) {
        engine.step();
    }
    EXPECT_EQ(engine.unattendedSchedulerSteps(), 0u)
        << "this machine needs no scheduler, so a step loop is the right way to drive it";
}

TEST(SchedulerDriving, ALegacyPolicyIsNeverCounted) {
    LegacyEngine engine;
    EXPECT_EQ(engine.initialize(), std::nullopt);
    for (int i = 0; i < 32; ++i) {
        engine.step();
    }
    EXPECT_EQ(engine.unattendedSchedulerSteps(), 0u)
        << "detection, not requirement: a policy without the constant is not accused";
}

}  // namespace
