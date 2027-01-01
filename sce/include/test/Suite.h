// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A test suite of the test profile as its runner reads it
// (docs/SCE_TEST_PROFILE.md §4.11, §11.7, §11.8, §12.2): the test cases in run
// order, each with its guard and the selection that runs it in a world of the
// suite's features, and the suite's module parameters; and the runner, which
// runs the cases a world selects one at a time, in that order.
//
// The tables are generated from the `test-case` and `test-suite` documents
// (a case's configuration from its `test-configuration`). They are data: what
// a case does is its components' machines, which the run drives
// (sce/include/test/TestCaseRun.h). The runner is a library function, with no
// `main`: a generated or hand-written test calls it with the system adapters
// that play the SUT (runSuite()), or with the recorded input trace of each
// test case (runSuiteWithTraces()), which the program of a generated suite
// does (sce/include/test/Runner.h).

#ifndef SCE_CPP_TEST_SUITE_H
#define SCE_CPP_TEST_SUITE_H

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "test/Configuration.h"
#include "test/Failure.h"
#include "test/ModuleParameters.h"
#include "test/Recorder.h"
#include "test/Refusal.h"
#include "test/Stop.h"
#include "test/SystemAdapter.h"
#include "test/TestCaseRun.h"
#include "test/Trace.h"
#include "test/Verdict.h"

namespace SCE::Test {

/// The features a world of a suite's feature model enables (ADR 0057 §2): a
/// configuration of the model, closed under its `requires` edges, which a run is
/// refused in where it is not (Suite::judged()).
using Features = std::set<std::string>;

/// A feature of the suite's feature model (docs/adr/0057, §2).
struct Feature {
    /// Its name.
    std::string name;
    /// The features it requires directly, by name: a world that has it has each
    /// of them.
    std::vector<std::string> required;
};

/// Whether @p world enables @p feature: the one test a selection is made of.
inline bool enabled(const Features &world, const std::string &feature) {
    return world.count(feature) != 0;
}

/**
 * @brief A `test-case` (§11.7): its name and what it runs in
 *
 * The configuration and the machines of its components are its
 * configuration's; the module parameters are the ids every component of the
 * configuration reads, which the suite must give, as it must each a map of a
 * system port names (needs()).
 */
struct TestCase {
    /// The test case's name in the suite and in the test log.
    std::string name;
    Configuration configuration;
    MachineFactory machines;
    std::vector<std::string> moduleParameters;
    /// The reader of its configuration's inputs, which a trace replayed for it
    /// is read with (runSuiteWithTraces()): which records each system port
    /// takes, and each record's value from its canonical form.
    InputReader inputs = noInputs;
    /// What it is to show, for whoever chooses it; none where its document does not
    /// say.
    std::optional<std::string> description = std::nullopt;

    /// The ids of the module parameters its components read, each once, by name.
    std::set<std::string> componentValues() const {
        return std::set<std::string>(moduleParameters.begin(), moduleParameters.end());
    }

    /// The ids of the module parameters whose values the maps of its configuration
    /// hand its system adapter (docs/adr/0247, D12), each once, by name. A component
    /// may read one of them too.
    std::set<std::string> testBedValues() const {
        std::set<std::string> ids;
        for (const SystemPort &port : configuration.systemPorts) {
            for (std::string &id : port.moduleParameters()) {
                ids.insert(std::move(id));
            }
        }
        return ids;
    }

    /// The ids of the module parameters a run of it needs a value of, each once, by
    /// name: those its components read, and those its maps hand over.
    std::set<std::string> needs() const {
        std::set<std::string> ids = componentValues();
        ids.merge(testBedValues());
        return ids;
    }

    /// The system ports it maps, as what makes its adapter is told of them, with
    /// the values of @p parameters its maps name. One no component port is mapped
    /// to is left out, which a generated configuration has none of (§11.6).
    std::vector<TestBedPort> testBedPorts(const ModuleParameters &parameters) const {
        std::vector<TestBedPort> ports;
        for (const SystemPort &port : configuration.systemPorts) {
            const auto mapped = std::find_if(configuration.mappings.begin(), configuration.mappings.end(),
                                             [&port](const auto &mapping) { return mapping.second == port.id; });
            if (mapped != configuration.mappings.end()) {
                ports.push_back(
                    TestBedPort{port.id, mapped->first, port.inputs, port.outputs, port.values(parameters)});
            }
        }
        return ports;
    }
};

/// A selection (§11.8): whether a world of the suite's features runs a test
/// case. A condition of ADR 0057's grammar, lowered to the features it names: a
/// function of the generated tables, or the selection a suite image holds.
using Selection = std::function<bool(const Features &world)>;

/// One `<sce:execute>` (§11.8, P11): a test case, its guard, and its selection.
struct Execute {
    TestCase testCase;
    /// The guard: the test case's time limit, if it has one.
    std::optional<Duration> guard;
    /// The selection, or none for a test case every world runs.
    Selection selection = nullptr;
    /// The most rounds one instant of the test case takes, if it states a
    /// bound (docs/adr/0242, D7).
    std::optional<std::uint32_t> maxRounds = std::nullopt;

    /// Whether @p world selects the test case (P11).
    bool isSelected(const Features &world) const {
        return !selection || selection(world);
    }

    /// What the adapter of a run of it with @p parameters is made for, a run @p stop
    /// stops.
    TestBed testBed(const ModuleParameters &parameters, const Stop &stop) const {
        return TestBed{testCase.name, testCase.testBedPorts(parameters), stop};
    }
};

/**
 * @brief A `test-suite` (§11.8): the features its test cases are selected by,
 *        its module parameters, and its test cases in run order; and what tells
 *        it from another of its name
 */
struct Suite {
    std::string name;
    /// The version its author gave it; none where its document gives none.
    std::optional<std::string> version;
    /// The digest of the documents its unit was generated from (docs/adr/0094), in
    /// lower-case hex, which tells two suites of one version and two contents
    /// apart; none where the tables are no generator's, or the generator was given
    /// no digest.
    std::optional<std::string> sourceHash;
    /// The features of its feature model, in the model's order; none where it
    /// imports no model.
    std::vector<Feature> features;
    /// The module parameters it declares, in its document's order.
    std::vector<ModuleParameter> moduleParameters;
    std::vector<Execute> executes;

    /**
     * @brief The module parameters a run of the test cases @p world selects
     *        hands its components and its system adapters: what @p given gives
     *        each the suite declares, and its default where it gives none
     *
     * Everything that does not fit is refused at once with Refusals
     * (docs/adr/0247, D4): a feature of the world the suite does not have or
     * whose requirements the world does not have; a value that does not belong
     * to the type of its parameter, whether a test case reads it or not; a value
     * of a parameter the suite does not declare; and a parameter a selected test
     * case reads that has neither a value nor a default. This is the judgement
     * runSuite() and runSuiteWithTraces() make before their first test case, so
     * what it takes neither refuses.
     */
    ModuleParameters judged(const Features &world, const GivenValues &given) const {
        std::vector<const Execute *> toRun;
        for (const Execute &execute : executes) {
            if (execute.isSelected(world)) {
                toRun.push_back(&execute);
            }
        }
        return judgedToRun(worldRefused(world), toRun, given);
    }

    /// judged(), for the runs of the test cases @p named names, as a test manager
    /// asks for them (docs/adr/0247, D4).
    ///
    /// Refused with the rest, after the world: a test case @p world does not select,
    /// and one the suite does not have. A module parameter that has neither a value
    /// nor a default is refused where a test case named here reads it.
    ModuleParameters judgedFor(const Features &world, const std::set<std::string> &named,
                               const GivenValues &given) const {
        std::vector<Refusal> refusals = worldRefused(world);
        std::set<std::string> unknown = named;
        std::vector<const Execute *> toRun;
        for (const Execute *execute : testCases(world)) {
            const std::string &name = execute->testCase.name;
            if (unknown.erase(name) == 0) {
                continue;
            }
            toRun.push_back(execute);
            if (!execute->isSelected(world)) {
                refusals.push_back(Refusal{name, TestCaseMisfit::NotSelected, "the world does not select it"});
            }
        }
        for (const std::string &name : unknown) {
            refusals.push_back(Refusal{name, TestCaseMisfit::Unknown, "the suite has no such test case"});
        }
        return judgedToRun(std::move(refusals), toRun, given);
    }

    /// Refuses @p world with Refusals where it is no world of the suite, everything
    /// of it that is not at once, as judged() does.
    void judgedWorld(const Features &world) const {
        std::vector<Refusal> refusals = worldRefused(world);
        if (!refusals.empty()) {
            throw Refusals(std::move(refusals));
        }
    }

    /// Each test case of the suite once, in the suite's order, as a run of it in
    /// @p world is made: by the first `<sce:execute>` of it the world selects, and by
    /// its first where the world selects none.
    std::vector<const Execute *> testCases(const Features &world) const {
        std::vector<const Execute *> listed;
        for (const Execute &execute : executes) {
            const auto other = std::find_if(listed.begin(), listed.end(), [&execute](const Execute *held) {
                return held->testCase.name == execute.testCase.name;
            });
            if (other == listed.end()) {
                listed.push_back(&execute);
            } else if (!(*other)->isSelected(world) && execute.isSelected(world)) {
                *other = &execute;
            }
        }
        return listed;
    }

private:
    /// The judgement of @p given for runs of the test cases @p toRun, after
    /// @p refusals, what was refused before it.
    ModuleParameters judgedToRun(std::vector<Refusal> refusals, const std::vector<const Execute *> &toRun,
                                 const GivenValues &given) const {
        ModuleParameters parameters;
        for (const ModuleParameter &parameter : moduleParameters) {
            auto judgement = parameter.judged(given);
            if (auto *value = std::get_if<ModuleParameterValue>(&judgement)) {
                parameters.set(parameter.id, std::move(*value));
            } else if (auto *refusal = std::get_if<Refusal>(&judgement)) {
                refusals.push_back(std::move(*refusal));
            } else if (const TestCase *reader = readerOf(toRun, parameter.id)) {
                refusals.push_back(
                    Refusal{parameter.id, ValueMisfit::Missing, reader->name + " reads it and it has no default"});
            }
        }
        for (const std::string &id : undeclared(toRun, given)) {
            refusals.push_back(
                given.has(id)
                    ? Refusal{id, ValueMisfit::Unknown, "the suite declares no such module parameter"}
                    : Refusal{id, ValueMisfit::Missing, "a test case reads it and the suite does not declare it"});
        }
        if (!refusals.empty()) {
            throw Refusals(std::move(refusals));
        }
        return parameters;
    }

    /// What of @p world is no world of the suite: a feature whose requirements it
    /// does not have, in the suite's order, and then each the suite does not
    /// have, by name.
    std::vector<Refusal> worldRefused(const Features &world) const {
        std::vector<Refusal> refusals;
        for (const Feature &feature : features) {
            if (!enabled(world, feature.name)) {
                continue;
            }
            std::string missing;
            for (const std::string &name : feature.required) {
                if (!enabled(world, name)) {
                    missing += (missing.empty() ? "" : " and ") + name;
                }
            }
            if (!missing.empty()) {
                refusals.push_back(Refusal{feature.name, FeatureMisfit::RequirementMissing,
                                           feature.name + " requires " + missing + ", which the world does not have"});
            }
        }
        for (const std::string &name : world) {
            const bool known = std::any_of(features.begin(), features.end(),
                                           [&name](const Feature &feature) { return feature.name == name; });
            if (!known) {
                refusals.push_back(Refusal{name, FeatureMisfit::Unknown, "the suite has no such feature"});
            }
        }
        return refusals;
    }

    /// The first test case of @p toRun that reads the module parameter @p id, for a
    /// component or for its system adapter; none where none does.
    static const TestCase *readerOf(const std::vector<const Execute *> &toRun, const std::string &id) {
        for (const Execute *execute : toRun) {
            if (execute->testCase.needs().count(id) != 0) {
                return &execute->testCase;
            }
        }
        return nullptr;
    }

    /// The module parameters the suite does not declare, by name, that @p given
    /// gives a value or a test case of @p toRun reads. A generated suite declares
    /// every one its test cases read, which the build has checked.
    std::set<std::string> undeclared(const std::vector<const Execute *> &toRun, const GivenValues &given) const {
        const std::vector<std::string> givenNames = given.names();
        std::set<std::string> ids(givenNames.begin(), givenNames.end());
        for (const Execute *execute : toRun) {
            ids.merge(execute->testCase.needs());
        }
        for (const ModuleParameter &parameter : moduleParameters) {
            ids.erase(parameter.id);
        }
        return ids;
    }
};

/// Gives the recorded input trace of a test case, given its name; throws
/// TraceRefusal, naming why, where there is none or it is not read.
using TraceSource = std::function<Trace(const std::string &testCase)>;

/// What the runner reports of one test case it ran.
struct CaseResult {
    /// The test case's name.
    std::string testCase;
    /// How its run ended: with a verdict and a test log, or with neither.
    TestCaseEnd end;

    /// The test log of this run of the test case in the suite @p suite, in its
    /// one canonical text (TestCaseResult::canonicalLog()); none of a run that was
    /// stopped or that the test system failed in, which has no verdict for the log
    /// to state.
    std::optional<std::string> canonicalLog(const std::string &suite) const {
        const TestCaseResult *result = end.result();
        return result == nullptr ? std::nullopt : std::optional<std::string>(result->canonicalLog(suite, testCase));
    }

    /// The verdict of the test case (P14), where its run has one.
    std::optional<Verdict> verdict() const {
        const TestCaseResult *result = end.result();
        return result == nullptr ? std::nullopt : std::optional<Verdict>(result->verdict);
    }
};

/// A test case run against its trace, with the record of what crossed its system
/// adapter (recordSuiteWithTraces()).
struct RecordedCase {
    /// The test case's name and how its run ended.
    CaseResult ran;
    /// What crossed its system adapter, as a trace of the test case, `inputs` and
    /// `outputs`, however its run ended; none for a test case whose trace was not
    /// played, for which nothing crossed.
    std::optional<Trace> record;
};

namespace detail {

/// The adapter a test case runs against, or why it has none.
using Adapted = std::variant<std::unique_ptr<SystemAdapter>, RunFailure>;

/// The player of the trace @p traces gives for @p testCase of @p suite, or why
/// there is none: the trace is not given, is of another suite or test case, or does
/// not fit the test case's configuration.
inline Adapted played(const Suite &suite, const TestCase &testCase, const TraceSource &traces) {
    const auto unfit = [](std::string why) {
        return RunFailure{RuntimeFailure::TraceUnfit, std::nullopt, std::move(why)};
    };
    try {
        const Trace trace = traces(testCase.name);
        if (trace.suite != suite.name || trace.testCase != testCase.name) {
            return unfit("the trace is of the test case '" + trace.testCase + "' of the suite '" + trace.suite + "'");
        }
        return std::make_unique<TraceAdapter>(trace, testCase.inputs);
    } catch (const TraceRefusal &refusal) {
        return unfit("the trace is refused: " + refusal.reason());
    }
}

/// The runner of runSuite(), runSuiteWithTraces() and recordSuiteWithTraces(): the
/// test cases @p world selects, with the values @p given gives, each against the
/// adapter @p adapterOf makes for its test bed, or failed before it started where
/// it makes none.
inline std::vector<CaseResult> runSelected(const Suite &suite, const Features &world, const GivenValues &given,
                                           const std::function<Adapted(const TestCase &, const TestBed &)> &adapterOf) {
    const ModuleParameters parameters = suite.judged(world, given);
    std::vector<CaseResult> results;
    for (const Execute &execute : suite.executes) {
        if (!execute.isSelected(world)) {
            continue;
        }
        const TestCase &testCase = execute.testCase;
        // The run's own stop, which its adapter has a copy of and may raise.
        const TestBed bed = execute.testBed(parameters, Stop());
        const Adapted adapted = adapterOf(testCase, bed);
        if (const auto *failure = std::get_if<RunFailure>(&adapted)) {
            // What a wait the stop ended answered is no failure, as it is none of
            // an adapter's.
            results.push_back(CaseResult{
                testCase.name, bed.stop.isStopped() ? TestCaseEnd(StoppedRun{})
                                                    : TestCaseEnd(FailedRun{0, {}, {}, *failure, std::nullopt})});
            continue;
        }
        TestCaseRun run(testCase.configuration, testCase.machines, *std::get<std::unique_ptr<SystemAdapter>>(adapted),
                        execute.guard, parameters);
        run.withMaxRounds(execute.maxRounds);
        results.push_back(CaseResult{testCase.name, run.runUnlessStopped(bed.stop)});
    }
    return results;
}

}  // namespace detail

/**
 * @brief Runs the test cases of @p suite that @p world selects (P11)
 *
 * One at a time, on the calling thread, in the suite's order, each a fresh run
 * from `NOW = 0` with fresh entities against the adapter @p adapters makes for its
 * TestBed. Each component reads the suite's module parameters, with the values
 * @p given gives in place of their defaults, and the test bed has those the maps
 * of the test case hand over.
 *
 * A world that is none of the suite's, and a value that is missing or does not
 * fit, are the caller's mistakes and no verdict of any test case: all of them
 * are refused at once, with Refusals, before any test case runs
 * (Suite::judged()). A test case for which @p adapters throws a TestSystemFailure,
 * or makes no adapter, has failed before it started (TestCaseEnd::failed()), and
 * the next is run all the same.
 */
inline std::vector<CaseResult> runSuite(const Suite &suite, const Features &world, const AdapterFactory &adapters,
                                        const GivenValues &given = GivenValues()) {
    return detail::runSelected(suite, world, given, [&](const TestCase &, const TestBed &bed) -> detail::Adapted {
        try {
            if (std::unique_ptr<SystemAdapter> adapter = adapters(bed)) {
                return detail::Adapted(std::move(adapter));
            }
            return RunFailure{RuntimeFailure::AdapterMissing, std::nullopt,
                              "no system adapter is given for the test case"};
        } catch (const TestSystemFailure &stated) {
            return stated.failure();
        }
    });
}

/**
 * @brief Runs the test cases of @p suite that @p world selects, each against
 *        its recorded input trace (docs/SCE_TTCN3_LANE.md §10.5)
 *
 * runSuite(), with the adapter of each test case a TraceAdapter that plays the
 * trace @p traces gives for its name, read by the test case's configuration
 * (TestCase::inputs).
 *
 * A test case whose trace is not given, is of another suite or test case, or
 * does not fit its configuration (a port that is no system port of it, a type
 * its port does not take, a value that does not belong to its type) has no
 * verdict: the test system failed before it started
 * (RuntimeFailure::TraceUnfit), and the failure names why. What runSuite()
 * refuses is refused here too, before any trace is asked for.
 */
inline std::vector<CaseResult> runSuiteWithTraces(const Suite &suite, const Features &world, const TraceSource &traces,
                                                  const GivenValues &given = GivenValues()) {
    return detail::runSelected(suite, world, given, [&](const TestCase &testCase, const TestBed &) {
        return detail::played(suite, testCase, traces);
    });
}

/**
 * @brief runSuiteWithTraces(), with the player of each test case's trace wrapped
 *        in a RecordingAdapter (docs/adr/0102, section 3)
 *
 * It records what crosses the player as the trace the runner's `--record-dir`
 * writes (docs/SCE_TTCN3_LANE.md §4): replayed, a record is the run it records.
 */
inline std::vector<RecordedCase> recordSuiteWithTraces(const Suite &suite, const Features &world,
                                                       const TraceSource &traces,
                                                       const GivenValues &given = GivenValues()) {
    // One for each test case that is run, in the order they are: none where the
    // trace was not played.
    std::vector<Record> records;
    std::vector<CaseResult> results =
        detail::runSelected(suite, world, given, [&](const TestCase &testCase, const TestBed &) -> detail::Adapted {
            detail::Adapted player = detail::played(suite, testCase, traces);
            auto *inner = std::get_if<std::unique_ptr<SystemAdapter>>(&player);
            if (inner == nullptr) {
                records.emplace_back();
                return player;
            }
            auto recorder = std::make_unique<RecordingAdapter>(std::move(*inner));
            records.push_back(recorder->record());
            return detail::Adapted(std::move(recorder));
        });
    std::vector<RecordedCase> recorded;
    recorded.reserve(results.size());
    for (std::size_t at = 0; at < results.size(); ++at) {
        std::optional<Trace> record;
        if (records[at]) {
            record = records[at]->trace(suite.name, results[at].testCase);
        }
        recorded.push_back(RecordedCase{std::move(results[at]), std::move(record)});
    }
    return recorded;
}

}  // namespace SCE::Test

#endif  // SCE_CPP_TEST_SUITE_H
