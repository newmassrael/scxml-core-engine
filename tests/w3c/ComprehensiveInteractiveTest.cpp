// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

/**
 * @file ComprehensiveInteractiveTest.cpp
 * @brief Comprehensive automated verification system for time-travel debugging
 *
 * Verifies step forward, step back, and reset operations work correctly
 * for ALL W3C SCXML tests using programmatic snapshot comparison.
 *
 * W3C SCXML Compliance: Tests maintain perfect state consistency across
 * all time-travel operations per W3C SCXML 3.13 microstep semantics.
 */

#include <algorithm>
#include <cctype>
#include <cstdlib>
#include <exception>
#include <filesystem>
#include <fstream>
#include <gtest/gtest.h>
#include <iostream>
#include <memory>
#include <optional>
#include <random>
#include <set>
#include <sstream>
#include <string>
#include <vector>

#include "BasicHttpFixtureListener.h"
#include "InteractiveTestRunner.h"
#include "ManualVerification.h"
#include "W3CTestRegistry.h"
#include "common/Logger.h"
#include "core/LogMacros.h"
#include "impl/SnapshotComparator.h"
#include "runtime/StateSnapshot.h"

namespace fs = std::filesystem;

namespace SCE::W3C {

/**
 * @brief The W3C test number of a fixture: 403 for "403a", 144 for "144"
 */
int testNumber(const std::string &fixtureId) {
    return std::stoi(fixtureId);
}

/**
 * @brief Why this build runs no case of a fixture, or nothing
 *
 * The only reason a case of this suite is not run, and it is the build's: a
 * fixture the conformance registry runs under its `http` harness needs the
 * BasicHTTP listener, which a ThreadSanitizer build cannot run
 * (BasicHttpFixtureListener::whyThisBuildServesNone, which the W3C runner
 * asks too).
 *
 * Every scenario compares a replay with the run it replays, and every
 * fixture's run is the same run each time: a delayed send comes due on the
 * scheduler's logical clock (SchedulerMode::MANUAL, which stepForward()
 * advances), not the wall clock, and the event a BasicHTTP post makes is in
 * the queue before the send that posted it returns
 * (BasicHttpFixtureListener). A fixture that cannot be loaded or started is
 * no reason either: loadFixture() fails the case, or passes it when the
 * refusal is the fixture's conformant outcome.
 */
std::optional<std::string> whyThisBuildRunsNone(const std::string &fixtureId) {
    if (W3CTestRegistry::needsHttpEndpoint(fixtureId)) {
        return BasicHttpFixtureListener::whyThisBuildServesNone();
    }
    return std::nullopt;
}

// CMake-configured resources path (absolute path to project root)
#ifndef SCE_PROJECT_ROOT
#define SCE_PROJECT_ROOT "."
#endif

// The fixture IDs or test numbers named on the command line
static std::vector<std::string> g_filteredTestIds;

/**
 * @brief Whether a command line argument names a fixture: a test number, or a
 * test number and its variant letter ("144", "403", "403a")
 */
bool isFixtureToken(const std::string &arg) {
    size_t digits = 0;
    while (digits < arg.size() && std::isdigit(static_cast<unsigned char>(arg[digits]))) {
        ++digits;
    }
    if (digits == 0) {
        return false;
    }
    return digits == arg.size() || (digits + 1 == arg.size() && std::islower(static_cast<unsigned char>(arg[digits])));
}

/**
 * @brief The fixtures to run: every fixture the conformance registry lists,
 * or those the command line or W3C_TEST_IDS names
 *
 * Supports two forms of selection:
 * 1. Environment variable: W3C_TEST_IDS=144,147,403a
 * 2. Command line: ./comprehensive_interactive_test 144 147 403
 *
 * A test number selects each of its variants (403 selects 403a, 403b and
 * 403c). The fixtures are the registry's, so a fixture the registry lists and
 * resources/ does not hold fails its cases instead of going unrun. A selection
 * that names no fixture runs no case, which GoogleTest reports as a failure.
 */
std::vector<std::string> getTestsToRun() {
    std::vector<std::string> tokens = g_filteredTestIds;
    if (tokens.empty()) {
        const char *envTestIds = std::getenv("W3C_TEST_IDS");
        if (envTestIds && !std::string(envTestIds).empty()) {
            std::stringstream ss{std::string(envTestIds)};
            std::string token;
            while (std::getline(ss, token, ',')) {
                token.erase(0, token.find_first_not_of(" \t"));
                token.erase(token.find_last_not_of(" \t") + 1);
                tokens.push_back(token);
            }
        }
    }

    const std::vector<std::string> fixtures = W3CTestRegistry::fixtureIds();
    if (tokens.empty()) {
        return fixtures;
    }

    std::vector<std::string> selected;
    for (const auto &fixtureId : fixtures) {
        const bool named = std::any_of(tokens.begin(), tokens.end(), [&fixtureId](const std::string &token) {
            if (token == fixtureId) {
                return true;
            }
            return isFixtureToken(token) && std::all_of(token.begin(), token.end(), ::isdigit) &&
                   std::stoi(token) == testNumber(fixtureId);
        });
        if (named) {
            selected.push_back(fixtureId);
        }
    }
    return selected;
}

/**
 * @brief The document of a fixture: resources/<number>/test<fixture>.scxml,
 * or its .txml where no .scxml is written; empty when neither is
 */
std::string getTestSCXMLPath(const std::string &fixtureId) {
    const std::string base =
        std::string(SCE_PROJECT_ROOT) + "/resources/" + std::to_string(testNumber(fixtureId)) + "/test" + fixtureId;

    if (fs::exists(base + ".scxml")) {
        return base + ".scxml";
    }
    if (fs::exists(base + ".txml")) {
        return base + ".txml";
    }
    return "";
}

/**
 * @brief How a fixture's document came to a scenario
 */
enum class FixtureLoad {
    /// Loaded and in its initial configuration: the scenario runs on it
    Started,
    /// Refused at load, and the fixture's verifier judges that refusal its
    /// conformant outcome: the case has passed, and there is no run to replay
    RefusedAsConformant,
};

/**
 * @brief Helper to capture current snapshot from InteractiveTestRunner
 *
 * Extracts complete state machine state for comparison.
 */
StateSnapshot captureCurrentSnapshot(InteractiveTestRunner &runner) {
    StateSnapshot snapshot;

    // Capture activeStates (W3C SCXML 3.13: preserve document order for time-travel debugging)
    snapshot.activeStates = runner.getActiveStates();

    // Where the run ended, if it has: its activeStates are empty once it has
    // (W3C SCXML Appendix D exitInterpreter)
    if (const std::string ended = runner.getTerminalState(); !ended.empty()) {
        snapshot.terminalState = ended;
    }

    // Capture stepNumber
    snapshot.stepNumber = runner.getCurrentStep();

    // Get last event name
    snapshot.lastEventName = runner.getLastEventName();

    // Note: dataModel, queues, scheduledEvents extraction requires additional API methods
    // For initial implementation, focus on activeStates and stepNumber

    return snapshot;
}

/**
 * @brief Find reference snapshot matching target stepNumber
 *
 * Stage 1 may capture duplicate snapshots at same step when FINAL_STATE is returned
 * (e.g., refs[1] and refs[2] both have stepNumber=1).
 *
 * This function searches for the matching snapshot using reverse iteration to find
 * the LAST occurrence, which represents the most recent state at that step number.
 *
 * @param snapshots Vector of reference snapshots from Stage 1
 * @param stepNumber Target step number to find
 * @return Iterator to matching snapshot, or snapshots.end() if not found
 */
std::vector<StateSnapshot>::const_iterator findSnapshotByStepNumber(const std::vector<StateSnapshot> &snapshots,
                                                                    int stepNumber) {
    // Use reverse iterator to find LAST occurrence (most recent snapshot at this step)
    auto rit = std::find_if(snapshots.rbegin(), snapshots.rend(),
                            [stepNumber](const StateSnapshot &snap) { return snap.stepNumber == stepNumber; });

    // Convert reverse iterator to forward iterator
    return (rit != snapshots.rend()) ? std::prev(rit.base()) : snapshots.end();
}

/**
 * @brief Parameterized test fixture for comprehensive interactive debugging verification
 */
class ComprehensiveInteractiveTest : public ::testing::TestWithParam<std::string> {
protected:
    void SetUp() override {
        // Set log level to warn to reduce noise
        Logger::setLevel(LogLevel::Warn);
    }

    void TearDown() override {
        // Cleanup
    }

    /**
     * @brief Load a fixture's document into `runner` and enter its initial
     * configuration
     *
     * Every step of this is the subject's: a fixture the registry lists whose
     * document is missing, does not load, or does not start fails the case that
     * asked for it. A skip here would count a fixture the suite never judged as
     * one it chose not to judge.
     *
     * A fixture the registry runs under its `http` harness is served first:
     * its BasicHTTP listener (httpListener_) is started, the machine publishes
     * its location, and what it receives is raised on the machine's queue.
     *
     * A refusal at load is judged rather than assumed to be a fault. Some
     * fixtures exist to be refused (test 301 names a `<script>` whose src cannot
     * be downloaded, and the platform must reject the document); their verdict
     * is their manual verifier's (manualVerifierFor), the one the W3C runner
     * gives, asked here about a run that was refused at load. When it passes
     * that run, `load` says so and the case has passed; a refusal of any other
     * fixture, or one its verifier does not accept, fails the case.
     */
    ::testing::AssertionResult loadFixture(InteractiveTestRunner &runner, const std::string &fixtureId,
                                           FixtureLoad &load);

private:
    /// The BasicHTTP listener of a fixture the registry runs under its `http`
    /// harness, started by loadFixture(). A member of the case, so it outlives
    /// the runner each scenario declares in its body, whose machine posts to it.
    std::unique_ptr<BasicHttpFixtureListener> httpListener_;
};

::testing::AssertionResult ComprehensiveInteractiveTest::loadFixture(InteractiveTestRunner &runner,
                                                                     const std::string &fixtureId, FixtureLoad &load) {
    load = FixtureLoad::Started;
    const std::string path = getTestSCXMLPath(fixtureId);
    if (path.empty()) {
        return ::testing::AssertionFailure() << "Test " << fixtureId
                                             << ": the conformance registry lists it and resources/ holds no document "
                                                "for it";
    }
    if (W3CTestRegistry::needsHttpEndpoint(fixtureId)) {
        try {
            httpListener_ = std::make_unique<BasicHttpFixtureListener>();
        } catch (const std::exception &e) {
            return ::testing::AssertionFailure()
                   << "Test " << fixtureId << ": the BasicHTTP listener it posts to did not start: " << e.what();
        }
        runner.setBasicHttpAccessUri(httpListener_->accessUri());
        httpListener_->deliverTo(runner.getEventRaiser());
    }
    if (!runner.loadSCXML(path)) {
        if (const ManualVerifier *verifier = manualVerifierFor(fixtureId)) {
            const ValidationResult verdict = verifier->judge(ManualRun{});  // A run refused at load
            if (verdict.finalResult == TestResult::PASS) {
                load = FixtureLoad::RefusedAsConformant;
                ::testing::Test::RecordProperty("refused_at_load", verdict.reason);
                return ::testing::AssertionSuccess();
            }
            return ::testing::AssertionFailure()
                   << "Test " << fixtureId << ": " << path
                   << " did not load, and its verifier does not accept the refusal: " << verdict.reason;
        }
        return ::testing::AssertionFailure() << "Test " << fixtureId << ": " << path << " did not load";
    }
    if (!runner.initialize()) {
        return ::testing::AssertionFailure()
               << "Test " << fixtureId << ": " << path << " loaded and did not enter its initial configuration";
    }
    return ::testing::AssertionSuccess();
}

/**
 * @brief Scenario 1: Forward-Back-Forward Determinism
 *
 * Verify: Forward N steps → Back N steps → Forward N steps = identical snapshots
 * Goal: Ensure step backward + step forward produces exact same execution path
 */
TEST_P(ComprehensiveInteractiveTest, ForwardBackwardDeterminism) {
    const std::string testId = GetParam();

    if (const auto why = whyThisBuildRunsNone(testId)) {
        GTEST_SKIP() << "Test " << testId << ": " << *why;
    }

    InteractiveTestRunner runner;
    FixtureLoad load = FixtureLoad::Started;
    ASSERT_TRUE(loadFixture(runner, testId, load));
    if (load == FixtureLoad::RefusedAsConformant) {
        return;  // The refusal was judged (loadFixture); there is no run to replay
    }

    // Stage 1: Execute forward steps and capture snapshots
    std::vector<StateSnapshot> forwardSnapshots;
    int maxSteps = 100;  // Safety limit
    int totalSteps = 0;

    for (int step = 0; step < maxSteps; step++) {
        // Capture snapshot at current state
        auto snapshot = captureCurrentSnapshot(runner);
        SCE_LOG_DEBUG("Stage 1: step={}, captured snapshot with stepNumber={}", step, snapshot.stepNumber);
        forwardSnapshots.push_back(snapshot);

        // Step forward
        auto result = runner.stepForward();

        // Check termination
        if (result == StepResult::FINAL_STATE || result == StepResult::NO_EVENTS_AVAILABLE) {
            totalSteps = step + 1;
            // Capture final snapshot
            auto finalSnapshot = captureCurrentSnapshot(runner);
            SCE_LOG_DEBUG("Stage 1: FINAL_STATE/NO_EVENTS_AVAILABLE, captured final snapshot with stepNumber={}",
                          finalSnapshot.stepNumber);
            forwardSnapshots.push_back(finalSnapshot);
            break;
        }

        if (result == StepResult::NO_EVENTS_READY) {
            // Scheduled events waiting - consider this end of execution
            totalSteps = step + 1;
            auto finalSnapshot = captureCurrentSnapshot(runner);
            SCE_LOG_DEBUG("Stage 1: NO_EVENTS_READY, captured final snapshot with stepNumber={}",
                          finalSnapshot.stepNumber);
            forwardSnapshots.push_back(finalSnapshot);
            break;
        }
    }

    // If reached maxSteps without termination, record total
    if (totalSteps == 0) {
        totalSteps = maxSteps;
        forwardSnapshots.push_back(captureCurrentSnapshot(runner));
    }

    // Stage 2: Step backward and verify each snapshot
    for (int step = totalSteps - 1; step >= 0; step--) {
        if (step == 0) {
            // Already at step 0, can't step back further
            break;
        }

        bool backwardSuccess = runner.stepBackward();
        ASSERT_TRUE(backwardSuccess) << "Test " << testId << ": Failed to step backward to step " << step - 1;

        // Capture current snapshot after stepping backward
        auto currentSnapshot = captureCurrentSnapshot(runner);

        // Compare with original forward snapshot at this step
        auto diff = SnapshotComparator::compare(forwardSnapshots[step - 1], currentSnapshot);

        EXPECT_TRUE(diff.isIdentical) << "Test " << testId << ": Snapshot mismatch at step " << step - 1
                                      << " after stepping backward\\n"
                                      << diff.format();

        if (!diff.isIdentical) {
            // Stop on first failure to avoid cascade of errors
            return;
        }
    }

    // W3C SCXML 3.13: Always reset before Stage 3 for deterministic replay
    // When totalSteps=1, Stage 2 skips all backward steps, leaving scheduler logical time advanced
    // Reset ensures both currentStep_ and scheduler logical time are restored to initial state
    SCE_LOG_DEBUG("Before reset, getCurrentStep()={}", runner.getCurrentStep());
    runner.reset();
    SCE_LOG_DEBUG("After reset, getCurrentStep()={}", runner.getCurrentStep());

    // Stage 3: Step forward again and verify determinism (replay)
    for (int step = 0; step < totalSteps; step++) {
        // Capture snapshot before stepping forward
        auto beforeSnapshot = captureCurrentSnapshot(runner);

        // Verify we're at the correct step
        EXPECT_EQ(beforeSnapshot.stepNumber, step)
            << "Test " << testId << ": Step number mismatch before forward step " << step;

        // Step forward
        auto result = runner.stepForward();

        // Capture snapshot after stepping forward
        auto afterSnapshot = captureCurrentSnapshot(runner);

        // Compare with original forward snapshot at next step
        if (static_cast<size_t>(step + 1) < forwardSnapshots.size()) {
            auto diff = SnapshotComparator::compare(forwardSnapshots[step + 1], afterSnapshot);

            EXPECT_TRUE(diff.isIdentical)
                << "Test " << testId << ": Forward replay mismatch at step " << step + 1 << "\n"
                << diff.format();

            if (!diff.isIdentical) {
                // Stop on first failure
                return;
            }
        }

        // Check if we've reached the end
        if (result == StepResult::FINAL_STATE || result == StepResult::NO_EVENTS_AVAILABLE ||
            result == StepResult::NO_EVENTS_READY) {
            break;
        }
    }
}

/**
 * @brief Scenario 2: Reset Replay Consistency
 *
 * Verify: Forward to end → Reset → Forward to end = identical execution
 * Goal: Ensure reset() correctly restores initial state and re-execution is deterministic
 */
TEST_P(ComprehensiveInteractiveTest, ResetReplayConsistency) {
    const std::string testId = GetParam();

    if (const auto why = whyThisBuildRunsNone(testId)) {
        GTEST_SKIP() << "Test " << testId << ": " << *why;
    }

    InteractiveTestRunner runner;
    FixtureLoad load = FixtureLoad::Started;
    ASSERT_TRUE(loadFixture(runner, testId, load));
    if (load == FixtureLoad::RefusedAsConformant) {
        return;  // The refusal was judged (loadFixture); there is no run to replay
    }

    // Stage 1: Execute to completion and capture all snapshots
    std::vector<StateSnapshot> firstRunSnapshots;
    int maxSteps = 100;

    for (int step = 0; step < maxSteps; step++) {
        firstRunSnapshots.push_back(captureCurrentSnapshot(runner));

        auto result = runner.stepForward();

        if (result == StepResult::FINAL_STATE || result == StepResult::NO_EVENTS_AVAILABLE ||
            result == StepResult::NO_EVENTS_READY) {
            firstRunSnapshots.push_back(captureCurrentSnapshot(runner));
            break;
        }
    }

    // Stage 2: Reset
    runner.reset();

    // Verify reset to step 0
    auto resetSnapshot = captureCurrentSnapshot(runner);
    EXPECT_EQ(resetSnapshot.stepNumber, 0) << "Test " << testId << ": Reset did not return to step 0";

    // Verify reset snapshot matches initial snapshot
    auto diff = SnapshotComparator::compare(firstRunSnapshots[0], resetSnapshot);
    EXPECT_TRUE(diff.isIdentical) << "Test " << testId << ": Reset snapshot differs from initial snapshot\n"
                                  << diff.format();

    // Stage 3: Re-execute and compare
    for (size_t step = 0; step < firstRunSnapshots.size() - 1; step++) {
        // Capture before stepping
        auto beforeSnapshot = captureCurrentSnapshot(runner);

        // Step forward
        auto result = runner.stepForward();

        // Capture after stepping
        auto afterSnapshot = captureCurrentSnapshot(runner);

        // Compare with first run
        if (step + 1 < firstRunSnapshots.size()) {
            auto diff = SnapshotComparator::compare(firstRunSnapshots[step + 1], afterSnapshot);

            EXPECT_TRUE(diff.isIdentical) << "Test " << testId << ": Reset replay mismatch at step " << step + 1 << "\n"
                                          << diff.format();

            if (!diff.isIdentical) {
                return;
            }
        }

        if (result == StepResult::FINAL_STATE || result == StepResult::NO_EVENTS_AVAILABLE ||
            result == StepResult::NO_EVENTS_READY) {
            break;
        }
    }
}

// Instantiate tests for all discovered W3C tests
// Use W3C_TEST_IDS environment variable to filter tests (e.g., W3C_TEST_IDS=144,147,192)
// Or pass test IDs as command line arguments (e.g., ./comprehensive_interactive_test 144 147 192)
/**
 * @brief Scenario 3: Complex Navigation Pattern
 *
 * Verify: Complex forward/backward/reset combinations maintain consistency
 * Pattern: Forward → Back → Forward → Back → Reset → Forward
 * Goal: Ensure snapshot consistency across non-linear navigation
 */
TEST_P(ComprehensiveInteractiveTest, ComplexNavigationPattern) {
    const std::string testId = GetParam();

    if (const auto why = whyThisBuildRunsNone(testId)) {
        GTEST_SKIP() << "Test " << testId << ": " << *why;
    }

    InteractiveTestRunner runner;
    FixtureLoad load = FixtureLoad::Started;
    ASSERT_TRUE(loadFixture(runner, testId, load));
    if (load == FixtureLoad::RefusedAsConformant) {
        return;  // The refusal was judged (loadFixture); there is no run to replay
    }

    // Stage 1: Execute forward and capture all snapshots
    std::vector<StateSnapshot> referenceSnapshots;
    int maxSteps = 100;

    for (int step = 0; step < maxSteps; step++) {
        referenceSnapshots.push_back(captureCurrentSnapshot(runner));

        auto result = runner.stepForward();

        if (result == StepResult::FINAL_STATE || result == StepResult::NO_EVENTS_AVAILABLE ||
            result == StepResult::NO_EVENTS_READY) {
            referenceSnapshots.push_back(captureCurrentSnapshot(runner));
            break;
        }
    }

    int totalSteps = static_cast<int>(referenceSnapshots.size()) - 1;

    // Stage 2: Adaptive complex navigation pattern based on available steps
    // Adapt pattern complexity to test length for comprehensive coverage

    if (totalSteps == 0) {
        // Only initial state - just verify reset
        runner.reset();
        auto snapshotReset = captureCurrentSnapshot(runner);
        auto diffReset = SnapshotComparator::compare(referenceSnapshots[0], snapshotReset);
        EXPECT_TRUE(diffReset.isIdentical) << "Test " << testId << ": Snapshot mismatch after reset\n"
                                           << diffReset.format();
        return;
    }

    // Pattern: Back to midpoint → Forward to end → Back to start → Reset → Forward to end
    int midPoint = totalSteps / 2;

    // CRITICAL FIX: Use runner's actual current step, not totalSteps index
    // After stage 1, runner might be at step N-1 even though totalSteps = N (due to FINAL_STATE)
    int currentStepBeforeBackward = runner.getCurrentStep();

    // Step 2.1: Back to midpoint (always execute, even if midPoint == 0)
    for (int i = currentStepBeforeBackward; i > midPoint; i--) {
        ASSERT_TRUE(runner.stepBackward()) << "Test " << testId << ": Failed to step back to " << i - 1;
    }

    auto snapshotMid = captureCurrentSnapshot(runner);
    auto itMid = findSnapshotByStepNumber(referenceSnapshots, snapshotMid.stepNumber);

    if (itMid != referenceSnapshots.end()) {
        auto diffMid = SnapshotComparator::compare(*itMid, snapshotMid);
        EXPECT_TRUE(diffMid.isIdentical) << "Test " << testId << ": Snapshot mismatch at midpoint after backward\n"
                                         << diffMid.format();
    }

    // Step 2.2: Forward to end
    for (int i = midPoint; i < totalSteps; i++) {
        auto result = runner.stepForward();
        if (result == StepResult::FINAL_STATE || result == StepResult::NO_EVENTS_AVAILABLE) {
            break;
        }
    }

    auto snapshotEnd = captureCurrentSnapshot(runner);
    auto itEnd = findSnapshotByStepNumber(referenceSnapshots, snapshotEnd.stepNumber);

    if (itEnd != referenceSnapshots.end()) {
        auto diffEnd = SnapshotComparator::compare(*itEnd, snapshotEnd);
        EXPECT_TRUE(diffEnd.isIdentical) << "Test " << testId << ": Snapshot mismatch at end after forward\n"
                                         << diffEnd.format();
    }

    // Step 2.3: Back to start
    int currentEnd = runner.getCurrentStep();
    for (int i = currentEnd; i > 0; i--) {
        ASSERT_TRUE(runner.stepBackward()) << "Test " << testId << ": Failed to step back to " << i - 1;
    }

    auto snapshotStart = captureCurrentSnapshot(runner);
    auto diffStart = SnapshotComparator::compare(referenceSnapshots[0], snapshotStart);
    EXPECT_TRUE(diffStart.isIdentical) << "Test " << testId << ": Snapshot mismatch at start after backward\n"
                                       << diffStart.format();

    // Step 2.4: Reset to step 0
    runner.reset();
    auto snapshotReset = captureCurrentSnapshot(runner);
    auto diffReset = SnapshotComparator::compare(referenceSnapshots[0], snapshotReset);
    EXPECT_TRUE(diffReset.isIdentical) << "Test " << testId << ": Snapshot mismatch after reset\n"
                                       << diffReset.format();

    // Step 2.5: Forward to end and verify
    for (int step = 0; step < totalSteps; step++) {
        auto result = runner.stepForward();

        auto currentSnapshot = captureCurrentSnapshot(runner);

        // Use helper function to find snapshot with matching stepNumber (finds LAST occurrence for duplicates)
        auto it = findSnapshotByStepNumber(referenceSnapshots, currentSnapshot.stepNumber);

        if (it != referenceSnapshots.end()) {
            auto diff = SnapshotComparator::compare(*it, currentSnapshot);
            EXPECT_TRUE(diff.isIdentical)
                << "Test " << testId << ": Snapshot mismatch at step " << currentSnapshot.stepNumber << " after reset\n"
                << diff.format();
        }

        if (result == StepResult::FINAL_STATE || result == StepResult::NO_EVENTS_AVAILABLE ||
            result == StepResult::NO_EVENTS_READY) {
            break;
        }
    }
}

/**
 * @brief Scenario 4: Multiple Reset Consistency
 *
 * Verify: Multiple reset cycles produce identical executions
 * Pattern: Execute → Reset → Execute → Reset → Execute
 * Goal: Ensure reset() is idempotent and deterministic across multiple cycles
 */
TEST_P(ComprehensiveInteractiveTest, MultipleResetConsistency) {
    const std::string testId = GetParam();

    if (const auto why = whyThisBuildRunsNone(testId)) {
        GTEST_SKIP() << "Test " << testId << ": " << *why;
    }

    InteractiveTestRunner runner;
    FixtureLoad load = FixtureLoad::Started;
    ASSERT_TRUE(loadFixture(runner, testId, load));
    if (load == FixtureLoad::RefusedAsConformant) {
        return;  // The refusal was judged (loadFixture); there is no run to replay
    }

    // Execute 3 cycles: Execute → Reset → Execute → Reset → Execute
    const int numCycles = 3;
    std::vector<std::vector<StateSnapshot>> allCycleSnapshots(numCycles);
    int maxSteps = 100;

    for (int cycle = 0; cycle < numCycles; cycle++) {
        // Execute to completion
        for (int step = 0; step < maxSteps; step++) {
            allCycleSnapshots[cycle].push_back(captureCurrentSnapshot(runner));

            auto result = runner.stepForward();

            if (result == StepResult::FINAL_STATE || result == StepResult::NO_EVENTS_AVAILABLE ||
                result == StepResult::NO_EVENTS_READY) {
                allCycleSnapshots[cycle].push_back(captureCurrentSnapshot(runner));
                break;
            }
        }

        // Reset for next cycle (except last cycle)
        if (cycle < numCycles - 1) {
            runner.reset();

            // Verify reset returns to step 0
            auto resetSnapshot = captureCurrentSnapshot(runner);
            EXPECT_EQ(resetSnapshot.stepNumber, 0)
                << "Test " << testId << ": Reset did not return to step 0 in cycle " << cycle + 1;

            // Verify reset matches initial state
            auto diff = SnapshotComparator::compare(allCycleSnapshots[0][0], resetSnapshot);
            EXPECT_TRUE(diff.isIdentical)
                << "Test " << testId << ": Reset snapshot differs from initial in cycle " << cycle + 1 << "\n"
                << diff.format();
        }
    }

    // Verify all cycles produced identical executions
    for (int cycle = 1; cycle < numCycles; cycle++) {
        EXPECT_EQ(allCycleSnapshots[cycle].size(), allCycleSnapshots[0].size())
            << "Test " << testId << ": Cycle " << cycle + 1 << " has different number of steps than cycle 1";

        size_t minSize = std::min(allCycleSnapshots[cycle].size(), allCycleSnapshots[0].size());
        for (size_t step = 0; step < minSize; step++) {
            auto diff = SnapshotComparator::compare(allCycleSnapshots[0][step], allCycleSnapshots[cycle][step]);
            EXPECT_TRUE(diff.isIdentical)
                << "Test " << testId << ": Cycle " << cycle + 1 << " differs at step " << step << "\n"
                << diff.format();

            if (!diff.isIdentical) {
                return;  // Stop on first mismatch
            }
        }
    }
}

/**
 * @brief Scenario 5: Random Navigation Stress Test
 *
 * Verify: Random navigation patterns maintain snapshot consistency
 * Pattern: Deterministic pseudo-random sequence of forward/backward/reset
 * Goal: Stress test time-travel debugging with unpredictable navigation
 */
TEST_P(ComprehensiveInteractiveTest, RandomNavigationStress) {
    const std::string testId = GetParam();

    if (const auto why = whyThisBuildRunsNone(testId)) {
        GTEST_SKIP() << "Test " << testId << ": " << *why;
    }

    InteractiveTestRunner runner;
    FixtureLoad load = FixtureLoad::Started;
    ASSERT_TRUE(loadFixture(runner, testId, load));
    if (load == FixtureLoad::RefusedAsConformant) {
        return;  // The refusal was judged (loadFixture); there is no run to replay
    }

    // Stage 1: Capture reference execution
    std::vector<StateSnapshot> referenceSnapshots;
    int maxSteps = 100;

    for (int step = 0; step < maxSteps; step++) {
        referenceSnapshots.push_back(captureCurrentSnapshot(runner));

        auto result = runner.stepForward();

        if (result == StepResult::FINAL_STATE || result == StepResult::NO_EVENTS_AVAILABLE ||
            result == StepResult::NO_EVENTS_READY) {
            referenceSnapshots.push_back(captureCurrentSnapshot(runner));
            break;
        }
    }

    int totalSteps = static_cast<int>(referenceSnapshots.size()) - 1;

    // Stage 2: Adaptive deterministic pseudo-random navigation (seed = testId for reproducibility)
    // Scale number of operations based on test length for comprehensive coverage
    std::mt19937 rng(static_cast<std::mt19937::result_type>(testNumber(testId)));
    std::uniform_int_distribution<int> actionDist(0, 2);  // 0=forward, 1=backward, 2=reset

    // Scale random operations: min 10, max 50, scaled by totalSteps
    int numRandomOps = std::min(50, std::max(10, totalSteps * 5));

    // CRITICAL FIX: Initialize from runner's actual current step, not 0
    // After stage 1, runner might be at step N-1 even though totalSteps = N (due to FINAL_STATE)
    int currentStep = runner.getCurrentStep();

    for (int op = 0; op < numRandomOps; op++) {
        int action = actionDist(rng);

        if (action == 0) {
            // Forward
            if (currentStep < totalSteps) {
                runner.stepForward();
                // CRITICAL FIX: Synchronize currentStep with runner's actual step after forward
                // Don't track independently - stepForward() may not change step (NO_EVENTS_READY)
                currentStep = runner.getCurrentStep();
            }
        } else if (action == 1) {
            // Backward
            if (currentStep > 0) {
                bool backwardSuccess = runner.stepBackward();
                // CRITICAL FIX: Synchronize currentStep with runner's actual step after backward
                // Only decrement if backward actually succeeded
                if (backwardSuccess) {
                    currentStep = runner.getCurrentStep();
                } else {
                    // Backward failed (e.g., already at step 0), sync with actual step
                    currentStep = runner.getCurrentStep();
                    // Don't fail the test - just adjust tracking
                    continue;
                }
            }
        } else {
            // Reset
            runner.reset();
            currentStep = 0;
        }

        // Verify snapshot consistency
        auto currentSnapshot = captureCurrentSnapshot(runner);

        // Use helper function to find snapshot with matching stepNumber (finds LAST occurrence for duplicates)
        auto itSnap = findSnapshotByStepNumber(referenceSnapshots, currentSnapshot.stepNumber);

        if (itSnap != referenceSnapshots.end()) {
            auto diff = SnapshotComparator::compare(*itSnap, currentSnapshot);
            EXPECT_TRUE(diff.isIdentical)
                << "Test " << testId << ": Snapshot mismatch at step " << currentSnapshot.stepNumber
                << " after random operation " << op << " (action=" << action << ")\n"
                << diff.format();

            if (!diff.isIdentical) {
                return;  // Stop on first mismatch
            }
        }
    }
}

INSTANTIATE_TEST_SUITE_P(AllW3CTests, ComprehensiveInteractiveTest, ::testing::ValuesIn(getTestsToRun()),
                         [](const ::testing::TestParamInfo<std::string> &info) { return "Test" + info.param; });

}  // namespace SCE::W3C

/**
 * @brief Custom main to support command line fixture filtering
 *
 * Usage:
 *   ./comprehensive_interactive_test              # Run every fixture of the registry
 *   ./comprehensive_interactive_test 144 147 192  # Run specific tests
 *   ./comprehensive_interactive_test 403a         # Run one variant of a test
 *
 * Also supports GTest flags:
 *   ./comprehensive_interactive_test 144 --gtest_repeat=3
 */
int main(int argc, char **argv) {
    // The fixture IDs and test numbers named, taken out of argv before
    // GoogleTest reads it
    std::vector<std::string> testIds;
    int newArgc = 1;  // Start with program name
    for (int i = 1; i < argc; ++i) {
        const std::string arg(argv[i]);
        if (SCE::W3C::isFixtureToken(arg)) {
            testIds.push_back(arg);
        } else {
            argv[newArgc++] = argv[i];
        }
    }

    if (!testIds.empty()) {
        SCE::W3C::g_filteredTestIds = testIds;

        std::cout << "Running tests: ";
        for (size_t i = 0; i < testIds.size(); ++i) {
            std::cout << testIds[i];
            if (i < testIds.size() - 1) {
                std::cout << ", ";
            }
        }
        std::cout << std::endl;
    }

    // Initialize GTest with filtered arguments (no test IDs in argv)
    ::testing::InitGoogleTest(&newArgc, argv);

    return RUN_ALL_TESTS();
}
