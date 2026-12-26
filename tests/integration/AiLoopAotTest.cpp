// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The AI supervision loop, driven through the C++ AOT engine.
//
// `examples/ai_loop/ai_loop.scxml` is a worked example: a statechart that
// supervises a long-running session, with `<parallel>` splitting the turn cycle
// from the liveness watch and the turn budget. Its sibling
// `backends/rust/tests/tests/ai_loop.rs` asks the Rust AOT engine these same
// questions; this file asks the C++ one, so a topology change that only one
// engine honours fails on the other.
//
// Why this file exists next to `examples/ai_loop/ai_loop_example.cpp` rather
// than inside it: the example asserts the OUTCOME of a run — that four
// scripted runs each end somewhere the document enumerates. Measured
// 2026-08-13 with `sce-build/tests/mutations/ai_loop_history_cpp.cases`:
// deleting the shared history filter outright left all four green, because a
// run whose `<history>` records nothing still converges. An outcome check
// cannot see a configuration, and the clauses this document exists to
// demonstrate are all about configurations. So the example stays a readable
// example, and the per-clause assertions live here where the rest of the
// integration suite is.
//
// Fixture: examples/ai_loop/ai_loop.scxml (shared with the Rust channel and
// with the example's own driver).

#include "ai_loop_sm.h"

#include <algorithm>
#include <cstdint>
#include <gtest/gtest.h>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "core/EventMetadata.h"
#include "core/HostProcessor.h"
#include "scripting/JSEngine.h"
#include "scripting/ScriptEngineProvider.h"

namespace SCE::Tests {

namespace {

using Machine = SCE::Generated::ai_loop::ai_loop;

/// The document's prompts and standing rules are datamodel values, so the
/// machine needs a live script engine. One per test keeps the runs
/// independent.
class AiLoopAotTest : public ::testing::Test {
protected:
    void SetUp() override {
        SCE::JSEngine::instance().initialize();
    }

    void TearDown() override {
        SCE::JSEngine::instance().shutdown();
    }

    /// Every state currently active, across all three regions. A parallel
    /// machine's claims are about the active SET, not about one current state.
    static std::vector<Machine::State> active(Machine &sm) {
        const auto states = sm.getPolicy().getActiveStates();
        return std::vector<Machine::State>(states.begin(), states.end());
    }

    /// A configuration as a set: the specification gives a configuration no
    /// order, so two are compared by their members alone.
    static std::vector<Machine::State> asSet(std::vector<Machine::State> states) {
        std::sort(states.begin(), states.end());
        return states;
    }

    static bool holds(Machine &sm, Machine::State state) {
        const auto states = active(sm);
        return std::find(states.begin(), states.end(), state) != states.end();
    }

    /// The verdict a completed turn is judged on.
    ///
    /// `judging` branches on `_event.data.done`, so `judge` is one of the two
    /// events this document requires a payload from — the host in
    /// `examples/ai_loop/ai_loop_example.cpp` composes exactly this JSON.
    /// Sending the event bare is not a shortcut with the same meaning:
    /// `_event.data` is then nil, indexing it raises `error.execution`
    /// (§scxml-5.9.1 has a failed `cond` raise and be treated as false), and
    /// the run takes the same third transition it would have taken on
    /// `done:false` while quietly counting an error per turn. Both channels
    /// drove it bare until 2026-08-23 and every scenario stayed green, which
    /// is why `ACorrectlyDrivenRunReportsNoErrors` now measures the count
    /// instead of trusting the outcome.
    static void verdict(Machine &sm, bool done) {
        sm.processEvent(Machine::Event::Judge,
                        SCE::Core::EventMetadata("judge", done ? R"({"done":true})" : R"({"done":false})"));
    }

    /// One completed turn: the session finished its work, and the loop decides
    /// what next.
    static void turn(Machine &sm) {
        sm.processEvent(Machine::Event::Turn_done);
        verdict(sm, false);
    }

    /// A machine whose datamodel can evaluate. Aliasing constructor with a
    /// no-op deleter — the provider owns the engine's lifetime and this
    /// `shared_ptr` is a non-owning view, the same idiom the example driver
    /// and the W3C AOT harness use.
    static void boot(Machine &sm) {
        // §scxml-6.2.5: the document declares its acts as sends a host serves,
        // so one has to be registered or the first act raises
        // `error.execution` instead of reaching anybody. This one performs
        // nothing and reports nothing, which is deliberate: what these
        // scenarios measure is the TOPOLOGY, and each supplies the events a
        // host would have produced at exactly the point it wants them. A
        // handler that answered would deliver the same events a second time.
        //
        // `examples/ai_loop/ai_loop_example.cpp` registers the real one.
        // Before `initialize()`, because `priming` performs its act on entry.
        sm.registerEventProcessor("x-sce-host",
                                  [](const SCE::HostSendRequest &) { return std::vector<SCE::HostSendResponse>{}; });
        sm.setScriptEngine(std::shared_ptr<SCE::IScriptEngine>(&SCE::ScriptEngineProvider::getScriptEngine(),
                                                               [](SCE::IScriptEngine *) {}));
        EXPECT_EQ(sm.initialize(), std::nullopt);
    }

    /// A run whose first prompt has been sent — where most scenarios start.
    static void start(Machine &sm) {
        boot(sm);
        sm.processEvent(Machine::Event::Prompt_sent);
    }

    /// Rendered into a failure message; a bare enum tells the reader nothing.
    static std::string describe(Machine &sm) {
        std::string out = "[";
        for (const auto state : active(sm)) {
            if (out.size() > 1) {
                out += " | ";
            }
            out += sm.getPolicy().getStateName(state);
        }
        return out + "]";
    }
};

}  // namespace

TEST_F(AiLoopAotTest, AllThreeRegionsAreLiveAtOnce) {
    Machine sm;
    start(sm);

    EXPECT_TRUE(holds(sm, Machine::State::Working) && holds(sm, Machine::State::Alive) &&
                holds(sm, Machine::State::Within))
        << "the cycle, the liveness watch and the budget are orthogonal regions and must all be "
           "active at once; got "
        << describe(sm);
}

TEST_F(AiLoopAotTest, ReflectionFiresOnSchedule) {
    Machine sm;
    start(sm);

    int at = 0;
    for (int n = 1; n <= 10; ++n) {
        turn(sm);
        if (holds(sm, Machine::State::Reflecting)) {
            at = n;
            break;
        }
    }

    EXPECT_EQ(at, 8) << "the document sets `reflect_every` to 8, so the eighth completed turn is "
                        "the one that reflects; reflection fired at turn "
                     << at;
}

TEST_F(AiLoopAotTest, ReflectionGoesThroughARestartAndTheLoopRePrimes) {
    Machine sm;
    start(sm);
    for (int n = 1; n <= 8; ++n) {
        turn(sm);
    }

    sm.processEvent(Machine::Event::Reflect_applied);
    ASSERT_TRUE(holds(sm, Machine::State::Restarting))
        << "a session reads its context, MCP config and memory once, at its start, so applying a "
           "reflection has to REPLACE the session rather than reconfigure it; active: "
        << describe(sm);

    sm.processEvent(Machine::Event::Session_ready);
    EXPECT_TRUE(holds(sm, Machine::State::Priming))
        << "a replaced session starts empty and must be primed with the current prompts before it "
           "can take a turn; active: "
        << describe(sm);
}

TEST_F(AiLoopAotTest, TheBudgetEndsTheRunFromWhereverTheCycleIs) {
    Machine sm;
    start(sm);

    for (int n = 1; n <= 60; ++n) {
        if (holds(sm, Machine::State::Reflecting)) {
            sm.processEvent(Machine::Event::Reflect_none);
        }
        if (sm.terminalState() == Machine::State::Exhausted) {
            break;
        }
        // W3C SCXML 3.4: a region of an active `<parallel>` always holds an
        // atomic state. A region that keeps its root and loses its leaf still
        // reads as "present" in the configuration while nothing in it can
        // fire again, so the run below would simply never reach its budget —
        // naming the turn it happened is the difference between a diagnosis
        // and a timeout.
        ASSERT_TRUE(holds(sm, Machine::State::Within) || holds(sm, Machine::State::Spent))
            << "the budget region holds neither of its states at turn " << n << "; active: " << describe(sm);
        turn(sm);
    }

    EXPECT_EQ(sm.terminalState(), Machine::State::Exhausted)
        << "the budget is its own region precisely so the turn count is not something `judging` "
           "has to remember to check; active: "
        << describe(sm);
}

TEST_F(AiLoopAotTest, AStandingInstructionAnswersWithoutWakingAnybody) {
    Machine sm;
    start(sm);

    sm.processEvent(Machine::Event::Turn_blocked);
    ASSERT_TRUE(holds(sm, Machine::State::Screening))
        << "a dialog is screened against the rules the person wrote in advance before anybody is "
           "woken; active: "
        << describe(sm);

    sm.processEvent(Machine::Event::Screen_matched);
    EXPECT_TRUE(holds(sm, Machine::State::Working) && !holds(sm, Machine::State::Paused))
        << "a matched rule is a decision the person already made, so the run carries on and nobody "
           "is woken; active: "
        << describe(sm);
}

TEST_F(AiLoopAotTest, AnUnmatchedDialogWakesThePersonWhoAnswers) {
    Machine sm;
    start(sm);

    sm.processEvent(Machine::Event::Turn_blocked);
    sm.processEvent(Machine::Event::Screen_none);
    ASSERT_TRUE(holds(sm, Machine::State::Paused))
        << "the loop answers only what the person decided in advance; anything else stops it and "
           "waits; active: "
        << describe(sm);

    sm.processEvent(Machine::Event::Turn_done);
    EXPECT_TRUE(holds(sm, Machine::State::Judging))
        << "once the person has answered, the turn completes where it left off; active: " << describe(sm);
}

// A person answering does not re-introduce the session to itself.
//
// `paused` is a sibling of `running`, so answering targets `judging` and enters
// `running` on the way - as an ANCESTOR. §scxml-D-addAncestorStatesToEnter adds
// such a state without its default initial child, and here the default is
// `priming`, whose `<onentry>` sends the opening prompt. An engine that gives
// every entered compound state its default leaves the cycle in two states at
// once and the host, reading the configuration, sends the start prompt again -
// measured 2026-08-15 on both AOT engines, with every W3C fixture green and the
// rest of this file green with them.
//
// The clause itself is pinned across all seven channels by
// `integration_resources/ancestor_entry_is_not_default_entry/`. This test is the
// worked example's own stake in it, so a regression here fails as a supervision
// bug rather than as an abstract entry-set one. The Rust channel asserts the
// same clause on the same document
// (`answering_a_question_does_not_re_prime_the_session`).
TEST_F(AiLoopAotTest, AnsweringAQuestionDoesNotRePrimeTheSession) {
    Machine sm;
    start(sm);

    sm.processEvent(Machine::Event::Turn_blocked);
    sm.processEvent(Machine::Event::Screen_none);
    sm.processEvent(Machine::Event::Turn_done);

    ASSERT_TRUE(holds(sm, Machine::State::Judging))
        << "the answered turn has to land in `judging`; active: " << describe(sm);
    EXPECT_FALSE(holds(sm, Machine::State::Priming))
        << "`running` has two children active at once. `priming` sends `prompt.start`, so a host "
           "driving this configuration re-sends the opening prompt every time a person answers a "
           "dialog; active: "
        << describe(sm);
}

TEST_F(AiLoopAotTest, HoldAndResumeReturnToExactlyWhereTheCycleWas) {
    Machine sm;
    start(sm);
    turn(sm);

    sm.processEvent(Machine::Event::Hold);
    ASSERT_TRUE(holds(sm, Machine::State::Paused))
        << "a person looking at the work holds the cycle; active: " << describe(sm);

    sm.processEvent(Machine::Event::Resume);
    EXPECT_TRUE(holds(sm, Machine::State::Working))
        << "resuming puts the cycle back to work rather than ending the run; active: " << describe(sm);
}

TEST_F(AiLoopAotTest, ResumeReturnsSomewhereTheHistoryDefaultDoesNot) {
    // `<history id="where">` declares `<transition target="working"/>` as its
    // default, so a hold taken while the cycle is in `working` resumes there
    // whether history recorded anything or not — the test above cannot tell a
    // working history from one that records nothing.
    //
    // `priming` is the one place the two answers differ. The machine comes up
    // there, `hold` is declared above the cycle so it reaches, and the history
    // default names `working` — so resuming into `priming` is only possible if
    // the configuration was really recorded. This is the assertion that turns
    // the shared `HistoryHelper` filter red when it is broken.
    Machine sm;
    boot(sm);

    ASSERT_TRUE(holds(sm, Machine::State::Priming))
        << "the run starts with a session that exists and has not been prompted; active: " << describe(sm);

    sm.processEvent(Machine::Event::Hold);
    ASSERT_TRUE(holds(sm, Machine::State::Paused))
        << "a person can take over before the first prompt as readily as after one; active: " << describe(sm);

    sm.processEvent(Machine::Event::Resume);
    EXPECT_TRUE(holds(sm, Machine::State::Priming) && !holds(sm, Machine::State::Working))
        << "`<history>` must restore the state the cycle was actually in; landing in `working` "
           "here is the history default answering instead, which is what a history that records "
           "nothing looks like; active: "
        << describe(sm);
}

TEST_F(AiLoopAotTest, ThePersonInterruptsTheInnerSessionByHand) {
    Machine sm;
    start(sm);

    sm.processEvent(Machine::Event::Turn_interrupted);
    ASSERT_TRUE(holds(sm, Machine::State::Paused) && !holds(sm, Machine::State::Screening))
        << "a person typing into the session directly is not a dialog to screen — the loop stops "
           "driving and stays out of the way; active: "
        << describe(sm);

    sm.processEvent(Machine::Event::Turn_interrupted);
    EXPECT_TRUE(holds(sm, Machine::State::Paused))
        << "further interruptions keep it paused rather than fighting the person for the session; "
           "active: "
        << describe(sm);
}

TEST_F(AiLoopAotTest, NobodyComes) {
    Machine sm;
    start(sm);

    sm.processEvent(Machine::Event::Turn_blocked);
    sm.processEvent(Machine::Event::Screen_none);
    sm.processEvent(Machine::Event::Unattended);

    EXPECT_EQ(sm.terminalState(), Machine::State::Blocked)
        << "a question nobody answers ends the run in an outcome the document names, rather than "
           "leaving it prompting into the dark; active: "
        << describe(sm);
}

TEST_F(AiLoopAotTest, APaneThatDiesMidTurnIsNoticedAndRebuilt) {
    Machine sm;
    start(sm);

    // The cycle is sitting in `working`, waiting for a turn that will never
    // come because the process is gone. `watch` is the region that sees it.
    sm.processEvent(Machine::Event::Session_lost);
    ASSERT_TRUE(holds(sm, Machine::State::Restarting) && holds(sm, Machine::State::Rebuilding))
        << "a dead session has to be noticed independently of where the turn cycle happens to be, "
           "which is why the watch is its own region; active: "
        << describe(sm);

    sm.processEvent(Machine::Event::Session_ready);
    EXPECT_TRUE(holds(sm, Machine::State::Priming) && holds(sm, Machine::State::Alive))
        << "both regions recover together: the run re-primes and the watch goes back to alive; "
           "active: "
        << describe(sm);
}

// W3C SCXML Appendix D getTransitionDomain: the three transitions on the
// `drive` region root carry `type="internal"`, and the document's own comment
// calls that load-bearing rather than decorative. Nothing measured it.
//
// An internal transition whose target descends from its compound source has
// that source as its domain, so `drive` is the whole of what exits and the
// sibling regions are left alone. Read as EXTERNAL -- by a document that omits
// the type, or by an engine that drops it -- the domain is the DOCUMENT ROOT,
// because findLCCA filters the proper ancestors to <state> and <scxml> and the
// only ancestor of a region root is the <parallel>. Every region would then
// exit and come back at its default.
//
// The two answers are distinguishable only while a sibling region is OFF its
// default, which is why `session.lost` comes first -- it puts `watch` in
// `rebuilding`. Firing `hold` on a run whose regions all sit at their defaults
// cannot tell the two apart, and that is why the 27 scenarios written before
// this one did not.
TEST_F(AiLoopAotTest, AnInternalRegionRootTransitionLeavesTheSiblingRegion) {
    Machine sm;
    start(sm);

    // Move `watch` off its default, so that a region restarted by too wide a
    // domain is a state this scenario can see.
    sm.processEvent(Machine::Event::Session_lost);
    ASSERT_TRUE(holds(sm, Machine::State::Rebuilding))
        << "precondition: the liveness watch has to be off its default, or nothing below can tell "
           "a domain that spared it from one that reset it; active: "
        << describe(sm);

    // Written on the region root, `type="internal"`.
    sm.processEvent(Machine::Event::Hold);
    EXPECT_TRUE(holds(sm, Machine::State::Paused))
        << "the transition's own target is entered whichever domain the engine resolved, so this "
           "half failing means it did not fire at all; active: "
        << describe(sm);
    EXPECT_TRUE(holds(sm, Machine::State::Rebuilding) && !holds(sm, Machine::State::Alive))
        << "an internal region-root transition has the region as its domain, so the watch keeps "
           "what it saw; reading `alive` here means the domain reached the document root and every "
           "region was restarted underneath the cycle; active: "
        << describe(sm);
}

TEST_F(AiLoopAotTest, OneCancelReachesEveryRegion) {
    Machine sm;
    start(sm);

    sm.processEvent(Machine::Event::Cancel);
    EXPECT_EQ(sm.terminalState(), Machine::State::Cancelled)
        << "cancel is one transition on the `<parallel>` itself rather than one per region, so a "
           "single event ends all three; active: "
        << describe(sm);
}

// §scxml-5.3: the machine answers what its own datamodel holds.
//
// A host supervising this loop has to size its own work against the budget the
// document declares. Without an accessor the only readable copy is the script
// engine's, reached with an engine handle, a session id and the variable's
// name spelled as a string — three things a consumer should not need, none of
// them checked by a compiler.
//
// The half that decides the shape is `turns`: it is authored 0 and assigned on
// every completed turn, so an accessor answering the AUTHORED literal would
// keep saying 0 for the whole run. What a consumer asks for is the value the
// machine is holding now, which is why the read goes to whoever owns the
// datamodel rather than to a copy taken at generation time.
//
// The Rust channel asserts the same clause on the same document
// (`the_machine_answers_what_its_own_datamodel_holds`), so an accessor that
// only one backend emits fails on the other.
TEST_F(AiLoopAotTest, TheMachineAnswersWhatItsOwnDatamodelHolds) {
    Machine sm;
    start(sm);

    EXPECT_EQ(sm.getPolicy().max_turns(), std::optional<int64_t>(40))
        << "the authored budget must be readable off the machine itself, in the host's own type";
    EXPECT_EQ(sm.getPolicy().reflect_every(), std::optional<int64_t>(8)) << "so must the reflection cadence";
    EXPECT_EQ(sm.getPolicy().screen_permissions(), std::optional<bool>(false))
        << "a standing answer to permission dialogs is a promise about what the loop may do "
           "unattended, and a host must be able to inspect it";

    ASSERT_EQ(sm.getPolicy().turns(), std::optional<int64_t>(0))
        << "no turn has completed yet, so the bookkeeping still reads its authored value";
    turn(sm);
    EXPECT_EQ(sm.getPolicy().turns(), std::optional<int64_t>(1))
        << "the accessor must report what the datamodel HOLDS, not what the document authored - a "
           "value frozen at generation time would still say 0 here, and `max_turns` itself is "
           "assigned in the consumer's own copy of this loop";
}

// The strategy a host edits is the strategy it can read back.
//
// The budget above is the numeric half of the datamodel. This is the other
// half, and it is the half the example's own comment calls editable: the north
// star, the milestone, the prompts built from them, the marker that ends the
// run. A supervisor that is going to send `start_prompt` has to be able to see
// what it is about to send, and a UI over this loop has nothing to display
// without these.
//
// They were unreadable for the same reason none of them looked unusual: the
// document spells its strings with `'...'`, and the classifier deciding which
// variables get an accessor tested for `"`. Eight of the sixteen declarations
// were silently untyped, so this file could assert the budget and pass while
// the strategy was not reachable at all.
//
// `start_prompt` is asserted through its parts rather than as one literal,
// because it is a concatenation: it exists to prove that a value the document
// COMPUTES from its strings is readable too, not only the ones it spells out.
//
// The Rust channel asserts the same clause on the same document
// (`the_strategy_a_host_edits_is_the_strategy_it_can_read_back`).
TEST_F(AiLoopAotTest, TheStrategyAHostEditsIsTheStrategyItCanReadBack) {
    Machine sm;
    start(sm);

    EXPECT_EQ(sm.getPolicy().done_marker(), std::optional<std::string>("MILESTONE REACHED"))
        << "the marker that decides when the run has converged must be readable off the machine - a "
           "host matching the session's report against it cannot ask the document";
    EXPECT_EQ(sm.getPolicy().north_star(),
              std::optional<std::string>("(edit me) the outcome this loop exists to reach"))
        << "the goal the author edits is the first thing a supervisor displays";
    EXPECT_EQ(sm.getPolicy().milestone(), std::optional<std::string>("(edit me) the next checkpoint on the way there"))
        << "so is the checkpoint it is working toward";

    const auto start_prompt = sm.getPolicy().start_prompt();
    ASSERT_TRUE(start_prompt.has_value())
        << "the prompt the loop sends into a fresh session must be readable before it is sent";
    EXPECT_NE(start_prompt->find("(edit me) the outcome this loop exists to reach"), std::string::npos)
        << "the composed prompt must carry the authored strings it was built from, so a host "
           "reading it sees what the session will receive: "
        << *start_prompt;
    EXPECT_NE(start_prompt->find("Report what you did"), std::string::npos)
        << "including the instruction half: " << *start_prompt;
}

// The standing instructions are readable, which is what makes them standing.
//
// `screen_rules` is the block that decides when a person is NOT woken. The
// document keeps it in the authored half deliberately - its own comment says the
// loop is carrying out a decision made in advance and written down - and a
// decision written down where nobody can read it back is indistinguishable from
// the loop deciding on its own authority. A supervisor showing a human "these
// three questions are being answered for you" has to get the list from the
// machine.
//
// The parts asserted here are the ones a reader acts on - which question is
// matched and what answer it gets - rather than the whole text, so that
// reformatting the block inside the document does not fail this.
//
// The Rust channel asserts the same clause on the same document
// (`the_standing_instructions_can_be_read_back_off_the_machine`), so a
// structured accessor that only one backend emits fails on the other.
TEST_F(AiLoopAotTest, TheStandingInstructionsCanBeReadBackOffTheMachine) {
    Machine sm;
    start(sm);

    const auto rules = sm.getPolicy().screen_rules();
    ASSERT_TRUE(rules.has_value())
        << "the standing-instruction table must be readable off the machine - a host that cannot "
           "list it cannot show anyone which questions are being answered without them";

    EXPECT_EQ(rules->rfind('[', 0), 0U) << "the block is authored as an array and must come back as one: " << *rules;
    for (const auto *question : {"design-decision", "design-proposal", "multiple-choice"}) {
        EXPECT_NE(rules->find(question), std::string::npos)
            << "`" << question << "` is screened by the document but absent from what the machine reports: " << *rules;
    }
    EXPECT_NE(rules->find("Rethink for the most durable answer"), std::string::npos)
        << "the reply a screened question receives is the half a person most needs to see, and it "
           "is what distinguishes carrying out a decision from making one: "
        << *rules;
}

// A structured variable answers with what it is holding, not with what it was
// declared as.
//
// The scalar readers refuse a value of another type, and this asserts the json
// one does too - from both directions. A write into the session must be visible,
// because a reader frozen at generation time would answer the document's literal
// for the whole run; and a scalar written into a variable declared structured
// must read as "cannot answer" rather than as the scalar's own JSON.
//
// The writes go through `setVariable`, which takes a value rather than source
// text. That is the half of the engine interface that is the same whichever
// engine a deployment injected - `evaluateExpression` takes the ENGINE's
// language - so a test written in either language would be asserting about the
// injection rather than about the reader.
//
// The Rust channel asserts the same clause on the same document
// (`a_structured_read_follows_the_assignment_and_refuses_another_type`).
TEST_F(AiLoopAotTest, AStructuredReadFollowsTheAssignmentAndRefusesAnotherType) {
    Machine sm;
    start(sm);

    ASSERT_TRUE(sm.getPolicy().sessionId_.has_value()) << "a started machine holds a session";
    const auto sessionId = sm.getPolicy().sessionId_.value();
    auto &scriptEngine = SCE::ScriptEngineProvider::getScriptEngine();

    auto later = std::make_shared<::ScriptObject>();
    later->properties["when"] = ::ScriptValue{std::string("later")};
    auto table = std::make_shared<::ScriptArray>();
    table->elements.push_back(::ScriptValue{later});
    ASSERT_TRUE(scriptEngine.setVariable(sessionId, "screen_rules", ::ScriptValue{table}).get().isSuccess())
        << "the session takes a structured value";

    const auto after = sm.getPolicy().screen_rules();
    ASSERT_TRUE(after.has_value()) << "a reassigned structured variable is still readable";
    EXPECT_NE(after->find("later"), std::string::npos)
        << "the reader answered with something other than what the session now holds: " << *after;
    EXPECT_EQ(after->find("design-decision"), std::string::npos)
        << "the reader answered with the authored table after the session was assigned another one: " << *after;

    ASSERT_TRUE(
        scriptEngine.setVariable(sessionId, "screen_rules", ::ScriptValue{static_cast<int64_t>(5)}).get().isSuccess())
        << "the session takes a scalar too";
    EXPECT_EQ(sm.getPolicy().screen_rules(), std::nullopt)
        << "a variable declared structured and now holding a number must report that the machine "
           "cannot answer. `5` is valid JSON, so a reader that forwarded whatever the serializer "
           "produced would hand a consumer a document shape that no longer exists.";
}

// What a reflection writes is what the restarted session is primed with.
//
// This is the loop's whole reason for having a restart state: `reflecting`
// rewrites the prompts and `restarting` replaces the session so a fresh one
// reads them. Both halves are invisible to an outcome - a run converges just the
// same whether the text it sent afterwards was the reflection's, the author's,
// or empty - so the example's own driver reads the prompts it actually sent and
// this reads what the machine holds.
//
// It is asserted because the example was wrong here: its host wrote
// `{"start_prompt":"","turn_prompt":"","milestone":"refined"}`, so the document
// came back holding two empty strings and the fresh session was primed with
// nothing at all, under a scenario titled "restarts into the improved prompts".
// Measured 2026-08-15 in the example's own output.
//
// The payload arrives through `processEvent(Event, const EventMetadata &)` -
// the public door a host with a payload to deliver uses - so what is under test
// includes the seam that carries `_event.data` into the three `<assign>`s.
// The Rust channel asserts the same clause on the same document
// (`what_a_reflection_writes_is_what_the_machine_then_holds`).
TEST_F(AiLoopAotTest, WhatAReflectionWritesIsWhatTheMachineThenHolds) {
    Machine sm;
    start(sm);

    const auto authored = sm.getPolicy().start_prompt();
    ASSERT_TRUE(authored.has_value()) << "a started loop can read its opening prompt";

    for (int n = 1; n <= 8; ++n) {
        turn(sm);
    }
    ASSERT_TRUE(holds(sm, Machine::State::Reflecting))
        << "the document sets `reflect_every` to 8, so the eighth completed turn reflects; active: " << describe(sm);

    sm.processEvent(Machine::Event::Reflect_applied,
                    SCE::Core::EventMetadata("reflect.applied", R"({"start_prompt":"Resuming. Milestone: refined",)"
                                                                R"("turn_prompt":"Continue toward: refined",)"
                                                                R"("milestone":"refined"})"));

    EXPECT_EQ(sm.getPolicy().milestone(), std::optional<std::string>("refined"))
        << "the reflection's milestone did not reach the datamodel, so the restart it is about to "
           "pay for improves nothing";

    const auto after = sm.getPolicy().start_prompt();
    ASSERT_TRUE(after.has_value()) << "the prompt a restarted session is primed with must still be readable";
    EXPECT_EQ(*after, "Resuming. Milestone: refined") << "the machine is not holding what the reflection wrote";
    EXPECT_NE(*after, *authored) << "the reflection has to have changed something, or this test would pass against a "
                                    "machine that ignored it";
    EXPECT_FALSE(after->empty()) << "an empty prompt is what a host sends when reflection erased it, and the run still "
                                    "converges - which is why this is asserted rather than watched";
}

// A machine that has not been booted cannot answer, and says so.
//
// The failure this refuses is the one a default-valued member would produce:
// a freshly constructed machine reporting the document's literal as though a
// session had been created and initialised it. Nothing has read the document
// at this point, so `nullopt` is the only honest answer.
TEST_F(AiLoopAotTest, AnUninitialisedMachineSaysItCannotAnswer) {
    Machine sm;

    EXPECT_EQ(sm.getPolicy().max_turns(), std::nullopt)
        << "before initialize() there is no session holding a datamodel, and answering 40 would be "
           "a claim about a run that has not started";
}

// The outcome the loop exists to reach, and the report it asks for first.
//
// The document's opening comment claims the outcomes are enumerated, and five
// finals spell them. Measured 2026-08-23: `converged` — the one a successful
// run ends in — was reached by no scenario in either channel, and neither was
// the `closing` state on the way to it. Both suites were green on nineteen
// clauses about a loop that had never been seen finishing.
//
// `closing` is asserted separately from the terminal because it is the whole
// reason the document does not send `judge` straight to a final: the session is
// asked for a closing report, and only the turn that answers it ends the run.
// A machine that jumped from the verdict to `converged` would satisfy a
// terminal-only check and lose the report.
TEST_F(AiLoopAotTest, TheRunConvergesThroughAClosingReport) {
    Machine sm;
    start(sm);

    sm.processEvent(Machine::Event::Turn_done);
    verdict(sm, true);

    ASSERT_TRUE(holds(sm, Machine::State::Closing))
        << "a `done` verdict asks for the closing report before ending the run; active: " << describe(sm);

    sm.processEvent(Machine::Event::Turn_done);

    EXPECT_EQ(sm.terminalState(), Machine::State::Converged)
        << "the turn that answers the closing report reaches `reported`, whose `<raise>` is what "
           "takes all three regions out at once; active: "
        << describe(sm);
}

// §scxml-5.9.1: a host that forgets the verdict can find out.
//
// `judging` reads `_event.data.done`. A `judge` that carries nothing leaves
// `_event.data` nil, indexing it fails, and the clause says a failed `cond`
// raises `error.execution` and is treated as false — so the run does exactly
// what a `done:false` verdict would do and heads into another turn. The two
// deliveries are indistinguishable from the configuration, from the datamodel
// and from the outcome: a loop driven this way never converges, however
// finished the session reports itself to be, and nothing says why.
//
// What tells them apart is the engine's own count. This is the same shape as
// `unhandled_error_is_observable` and `undecodable_payload_is_reported`: the
// behaviour is correct per the spec, and the defect would be that it is
// unobservable.
TEST_F(AiLoopAotTest, AVerdictWithoutItsPayloadIsReported) {
    Machine sm;
    start(sm);

    sm.processEvent(Machine::Event::Turn_done);
    sm.processEvent(Machine::Event::Judge);

    EXPECT_TRUE(holds(sm, Machine::State::Working))
        << "a `cond` that could not be evaluated is treated as false, so the cycle takes the "
           "unconditional third transition and works another turn; active: "
        << describe(sm);
    EXPECT_EQ(sm.unhandledErrorEvents(), 1u)
        << "the payload-less verdict raised no error a host could count, so a run that will never "
           "converge looks exactly like one that has not converged yet";
    EXPECT_EQ(sm.lastUnhandledError(), std::optional<Machine::Event>(Machine::Event::Error_execution))
        << "the count has to name what it counted; a host reading only a number cannot tell a "
           "failed `cond` from a failed action";
}

// The floor that makes the count above a measurement.
//
// A counter asserted only where it is expected to move measures half of what
// it claims: `AVerdictWithoutItsPayloadIsReported` would pass just as well
// against an engine that raised `error.execution` on every event. So the same
// run, driven the way `ai_loop_example.cpp` drives it, has to raise nothing at
// all — through the reflection and the restart it pays for, which is where the
// document's other payload-carrying event lands.
TEST_F(AiLoopAotTest, ACorrectlyDrivenRunReportsNoErrors) {
    Machine sm;
    start(sm);

    for (int n = 1; n <= 8; ++n) {
        turn(sm);
    }
    ASSERT_TRUE(holds(sm, Machine::State::Reflecting))
        << "the eighth completed turn reflects; active: " << describe(sm);

    sm.processEvent(Machine::Event::Reflect_applied,
                    SCE::Core::EventMetadata("reflect.applied", R"({"start_prompt":"Resuming. Milestone: refined",)"
                                                                R"("turn_prompt":"Continue toward: refined",)"
                                                                R"("milestone":"refined"})"));
    sm.processEvent(Machine::Event::Session_ready);
    sm.processEvent(Machine::Event::Prompt_sent);
    turn(sm);

    EXPECT_EQ(sm.unhandledErrorEvents(), 0u)
        << "a run driven the way the document's own host drives it raises nothing; an error here "
           "means the two are not asking the machine the same thing, and the channel would be "
           "asserting clauses about a path no deployment takes";
}

// Rebuilding more often than the author allowed is a spent budget, not a
// broken document.
//
// `max_restarts` bounds how many times a session may be replaced. Measured
// 2026-08-23: neither channel named it, so `stuck` — one of the two states
// that reach `exhausted` — was reachable only in prose. The budget region's
// `max_turns` had a witness; this one had none, and the two are different
// mechanisms that happen to share a terminal.
//
// A lost session is the cheap way in: `drive` answers `session.lost` with a
// restart from wherever the cycle is, which is the same door reflection uses
// and the one a real deployment hits when a process dies.
TEST_F(AiLoopAotTest, ASessionReplacedPastItsBudgetReportsStuck) {
    Machine sm;
    start(sm);

    const auto allowed = sm.getPolicy().max_restarts();
    ASSERT_TRUE(allowed.has_value()) << "the document declares a restart budget";

    for (int64_t n = 1; n <= *allowed; ++n) {
        sm.processEvent(Machine::Event::Session_lost);
        sm.processEvent(Machine::Event::Session_ready);
        ASSERT_TRUE(holds(sm, Machine::State::Priming))
            << "replacement " << n << " of " << *allowed
            << " is within the budget, so the fresh session is primed with whatever the loop has "
               "written by now; active: "
            << describe(sm);
    }

    sm.processEvent(Machine::Event::Session_lost);
    sm.processEvent(Machine::Event::Session_ready);

    EXPECT_EQ(sm.terminalState(), Machine::State::Exhausted)
        << "the replacement past `max_restarts` reaches `stuck`, which reports the run as exhausted "
           "rather than failed; active: "
        << describe(sm);
}

// §scxml-6.2.5: the document tells a host what to do, in its own words.
//
// Every scenario above registers a handler that answers nothing, because what
// they measure is the topology and each supplies its own events. That makes
// them blind to the thing this scenario asserts: with a silent handler, a
// `<send>` that LOST its `type="x-sce-host"` behaves exactly like one that kept
// it — nothing is delivered either way — so the whole conversion could rot back
// to targetless sends with both channels green.
//
// So this one records instead of ignoring. It pins that entering `priming` asks
// the host to prompt, and that the prompt text rides ON the act: the host is
// TOLD what to send rather than reaching into the datamodel behind the machine
// to find out, which is the difference the conversion bought.
TEST_F(AiLoopAotTest, TheDocumentDeclaresItsActsToTheHost) {
    std::vector<std::pair<std::string, std::string>> seen;

    Machine sm;
    sm.registerEventProcessor("x-sce-host", [&seen](const SCE::HostSendRequest &req) {
        const auto it = req.params.find("text");
        seen.emplace_back(req.eventName,
                          it == req.params.end() || it->second.empty() ? std::string{} : it->second.front());
        return std::vector<SCE::HostSendResponse>{};
    });
    sm.setScriptEngine(std::shared_ptr<SCE::IScriptEngine>(&SCE::ScriptEngineProvider::getScriptEngine(),
                                                           [](SCE::IScriptEngine *) {}));
    EXPECT_EQ(sm.initialize(), std::nullopt);

    ASSERT_FALSE(seen.empty()) << "entering `priming` asked the host for nothing at all";
    EXPECT_EQ(seen.front().first, "prompt.start") << "entering `priming` did not ask the host to prompt";
    EXPECT_NE(seen.front().second.find("North star:"), std::string::npos)
        << "the act carried no prompt, so a host would have to reach past the machine for one: " << seen.front().second;
}

// The sibling of `OneCancelReachesEveryRegion`.
//
// The document writes `fail` and `cancel` once each on the `<parallel>` and
// says so in a comment — one transition rather than one per region, because a
// run ends as a whole. Only `cancel` was asserted, and the two are not the
// same claim: they are separate transitions to separate terminals, and a
// consumer distinguishing "the run broke" from "somebody stopped it" reads
// which final it ended in.
TEST_F(AiLoopAotTest, AFailureEndsTheWholeRun) {
    Machine sm;
    start(sm);

    sm.processEvent(Machine::Event::Fail);

    EXPECT_EQ(sm.terminalState(), Machine::State::Failed)
        << "`fail` is written on the `<parallel>` itself, so one event takes all three regions to "
           "`failed` — a different outcome from `cancelled`, which is what tells a broken run from "
           "a stopped one; active: "
        << describe(sm);
}

// The sibling of `a_run_journalled_as_names_resumes_where_it_stopped`.
//
// A supervision loop outlives the process that runs it: the session it
// supervises is hours long and the thing driving it gets deployed, restarted
// and moved. So the question this asks is the one a host actually has — can
// where the machine WAS be written down as text, and can that text put it
// back?
//
// Text is the whole point. An enumerator is a build artefact of one binary and
// the process that resumes is a different one, so the journal here is
// `std::string`, exactly what a host would put in a file. `getStateName`
// publishes it and `getStateFromName` reads it back.
//
// And the resume must perform NOTHING. Every act this document declares is a
// `<send type="x-sce-host">` in an `<onentry>`, so an entry replay would post
// the run's earlier prompts a second time to a peer that already answered
// them. That is what the recording handler below measures, and it is invisible
// to any assertion about the configuration — the machine looks right either
// way.
TEST_F(AiLoopAotTest, ARunJournalledAsNamesResumesWhereItStopped) {
    std::vector<std::string> journal;
    std::string journalledCurrent;
    {
        Machine ran;
        start(ran);
        turn(ran);
        turn(ran);

        for (const auto state : active(ran)) {
            journal.emplace_back(ran.getPolicy().getStateName(state));
        }
        journalledCurrent = ran.getPolicy().getStateName(ran.getCurrentState());
        ASSERT_NE(std::find(journal.begin(), journal.end(), std::string{"working"}), journal.end())
            << "the journal is meant to be taken mid-run, with the cycle at work; it reads " << describe(ran);
    }

    // A new machine, holding nothing but those strings.
    std::vector<Machine::State> configuration;
    for (const auto &name : journal) {
        const auto state = Machine::PolicyType::getStateFromName(name.c_str());
        ASSERT_TRUE(state.has_value())
            << "`" << name
            << "` is a name this policy published through getStateName and it did not read back, "
               "so a configuration cannot survive its own record";
        configuration.push_back(*state);
    }
    const auto current = Machine::PolicyType::getStateFromName(journalledCurrent.c_str());
    ASSERT_TRUE(current.has_value()) << "the current state's own name `" << journalledCurrent << "` did not read back";

    std::vector<std::string> performed;
    Machine resumed;
    resumed.registerEventProcessor("x-sce-host", [&performed](const SCE::HostSendRequest &req) {
        performed.push_back(req.eventName);
        return std::vector<SCE::HostSendResponse>{};
    });
    resumed.setScriptEngine(std::shared_ptr<SCE::IScriptEngine>(&SCE::ScriptEngineProvider::getScriptEngine(),
                                                                [](SCE::IScriptEngine *) {}));
    // Deliberately NOT initialize(): that is the other door, and it would run
    // the entry actions this one exists to skip.
    const auto verdict = resumed.enterAt(configuration, *current);
    ASSERT_EQ(verdict, SCE::Core::ConfigurationRejection::None)
        << "a configuration this document published is one it can be put back into, but enterAt "
           "refused: "
        << verdict.describe();

    EXPECT_EQ(asSet(active(resumed)), asSet(configuration))
        << "the machine came back somewhere other than where the journal said it was: " << describe(resumed);
    EXPECT_EQ(resumed.getCurrentState(), *current);
    EXPECT_TRUE(resumed.isRunning());
    EXPECT_TRUE(performed.empty())
        << "resuming performed " << performed.size()
        << " act(s), which is the replay enterAt exists to avoid — a host would see the run's "
           "earlier prompts sent a second time";
}

// The sibling of `every_state_a_run_reaches_reads_back_from_its_own_name`.
//
// A name that does not read back is a state a resume cannot reach, and the
// only way to find one is to walk the document rather than to list its states:
// a written-out list is exactly what this method exists to replace, and it
// ages the moment a state is added.
//
// So the states are collected by RUNNING the loop down its branches, and every
// one a run actually stood in has to survive the round trip. The floor is what
// keeps a broken walk from reading as a pass — an empty sweep round-trips
// perfectly.
TEST_F(AiLoopAotTest, EveryStateARunReachesReadsBackFromItsOwnName) {
    std::vector<Machine::State> seen;
    const auto record = [&seen](Machine &sm) {
        const auto note = [&seen](Machine::State state) {
            if (std::find(seen.begin(), seen.end(), state) == seen.end()) {
                seen.push_back(state);
            }
        };
        for (const auto state : sm.getPolicy().getActiveStates()) {
            note(state);
        }
        // §scxml-D-exitInterpreter leaves the configuration empty once a
        // top-level `<final>` is reached, so the one a run ended in is read
        // from where it is recorded rather than from the active set.
        if (const auto ended = sm.terminalState()) {
            note(*ended);
        }
    };

    {
        Machine sm;
        start(sm);
        record(sm);
        for (int i = 0; i < 60; ++i) {
            if (holds(sm, Machine::State::Reflecting)) {
                record(sm);
                sm.processEvent(Machine::Event::Reflect_applied);
                record(sm);
                sm.processEvent(Machine::Event::Session_ready);
            }
            if (sm.terminalState() == Machine::State::Exhausted) {
                break;
            }
            turn(sm);
            record(sm);
        }
        record(sm);
    }
    {
        Machine sm;
        start(sm);
        sm.processEvent(Machine::Event::Turn_done);
        // Recorded here, before the verdict, because `judging` is where a
        // completed turn WAITS — the only state in the cycle a host reaches by
        // sending nothing. Every other branch of this walk records after driving
        // the machine on, and that is exactly how `judging` stayed unvisited
        // while the floor below read as satisfied.
        record(sm);
        verdict(sm, true);
        record(sm);
        sm.processEvent(Machine::Event::Turn_done);
        record(sm);
    }
    {
        Machine sm;
        start(sm);
        sm.processEvent(Machine::Event::Turn_blocked);
        record(sm);
        sm.processEvent(Machine::Event::Screen_none);
        record(sm);
        sm.processEvent(Machine::Event::Unattended);
        record(sm);
    }
    {
        Machine sm;
        start(sm);
        sm.processEvent(Machine::Event::Hold);
        record(sm);
        sm.processEvent(Machine::Event::Resume);
        record(sm);
    }
    {
        Machine sm;
        start(sm);
        sm.processEvent(Machine::Event::Session_lost);
        record(sm);
        sm.processEvent(Machine::Event::Session_ready);
        record(sm);
    }
    {
        Machine sm;
        start(sm);
        sm.processEvent(Machine::Event::Cancel);
        record(sm);
    }
    {
        Machine sm;
        start(sm);
        sm.processEvent(Machine::Event::Fail);
        record(sm);
    }

    // A floor, not a target: a walk that stopped reaching states would
    // round-trip an empty list perfectly and read as a pass.
    //
    // 21 is measured rather than chosen. The document declares 25 states and
    // the four below are unreachable to any reader of the configuration, so a
    // floor of 25 would retire this test and the 20 it used to hold understated
    // the walk by one.
    ASSERT_GE(seen.size(), 21u) << "the walk reached only " << seen.size()
                                << " state(s); the branches below it are not being driven";

    // The other side of that ratchet, and the reason the number above is a
    // measurement: these four are inner `<final>`s whose `<onentry>` is a
    // `<raise>` that ends the run in the SAME macrostep — `reported` raises
    // `run.converged`, `stuck` and `spent` raise `run.exhausted`, `abandoned`
    // raises `run.blocked` — so a configuration read taken between macrosteps
    // can never stand in one. Nothing else in the document is like that.
    //
    // Asserting their ABSENCE is what keeps 21 honest from above: make one of
    // them observable, or extend the walk to reach it, and this fails until the
    // floor is raised with it.
    for (const char *unobservable : {"abandoned", "reported", "spent", "stuck"}) {
        const auto state = Machine::PolicyType::getStateFromName(unobservable);
        ASSERT_TRUE(state.has_value()) << "`" << unobservable << "` is a state this document declares";
        EXPECT_EQ(std::find(seen.begin(), seen.end(), *state), seen.end())
            << "`" << unobservable << "` was reached, so the ceiling this test documents has moved: "
            << "raise the floor above to match what the walk now stands in";
    }

    for (const auto state : seen) {
        const char *name = Machine::PolicyType::getStateName(state);
        const auto back = Machine::PolicyType::getStateFromName(name);
        ASSERT_TRUE(back.has_value()) << "`" << name << "` is a name this policy published and it did not read back";
        EXPECT_EQ(*back, state) << "`" << name << "` read back as a different state";
    }
}

}  // namespace SCE::Tests
