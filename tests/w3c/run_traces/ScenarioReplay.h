// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The replay of a scenario of the properties judge by the C++ lane (docs/adr/0115, D15 and the
// converse of D8), which the tests of the turnstile's scenarios (AScenarioOfTheTurnstileIsItsRunTest.cpp)
// and of the placard's (tests/integration/AScenarioHandsAChildWhatAPeerSentItTest.cpp) each give a
// machine its inputs and hold its run with: it reads a scenario's inputs, gives them to the machine on a
// manual clock with its trace port on, and holds the run the port is told to the recorded run
// `<name>.cpp.json` beside the scenario, byte for byte.
//
// The harness gives an input once the machine has taken every step it can, which
// is after the step the input names unless the model's environment put it on the
// queue in the middle of a macrostep. A macrostep that also sends to its own
// external queue after that point would take the two in another order here; the
// judge then finds the runs part, which is a defect of this harness to settle,
// and not a verdict about the document. A delayed send comes due by the clock
// moving to the next deadline, which is the earliest: a scenario in which the
// model's time makes a later one due first is one no clock replays, and the judge
// finds that too.
// That move makes every send of the deadline due at once, where the model may
// make them due one at a time with steps between: a `due` input that finds no
// send pending was given by the move before it, and gives nothing. Sends of one
// deadline the model makes due around another event are a run no clock replays
// either.
//
// An input that names a child came to that child from outside the machine's tree (docs/adr/0261, D5), and
// reaches it through the router the machine's host gave it.

#pragma once

#include "common/SceClock.h"
#include "core/TracePort.h"
#include "scenario/ChildSessions.h"
#include "scenario/Replay.h"
#include "scripting/ScriptEngineProvider.h"

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <gtest/gtest.h>
#include <iterator>
#include <memory>
#include <nlohmann/json.hpp>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace SCE::Tests::ScenarioReplay {

/// What a scenario's file is named by after its name (`sce_build::formal::replay::SCENARIO_SUFFIX`).
inline constexpr const char *SCENARIO_SUFFIX = ".scenario.json";

/// Where an event the environment put on the external queue came from.
enum class InputKind {
    /// It came from outside.
    Arrive,
    /// A delayed send the machine made came due.
    Due,
};

/// One event the environment put on the external queue during a scenario.
struct Input {
    InputKind kind = InputKind::Arrive;
    /// How many steps of the run were over when it came, from 1.
    std::size_t after = 0;
    std::string event;
    /// The data its event carries (docs/adr/0156, D17), the JSON its delivery reads, its
    /// fields in the saved form; empty for an event that carries none.
    std::string data;
    /// The child session it came to, the ids of the invokes that started it joined by `/`; empty for
    /// an input that came to the machine.
    std::string child;

    bool operator==(const Input &other) const {
        return kind == other.kind && after == other.after && event == other.event && data == other.data &&
               child == other.child;
    }
};

/// Each scenario in `dir`, by its name, in the order of the names.
inline std::vector<std::pair<std::string, std::filesystem::path>> scenarios(const std::filesystem::path &dir) {
    std::vector<std::pair<std::string, std::filesystem::path>> found;
    const std::string suffix = SCENARIO_SUFFIX;
    for (const auto &entry : std::filesystem::directory_iterator(dir)) {
        const std::string file = entry.path().filename().string();
        if (file.size() > suffix.size() && file.compare(file.size() - suffix.size(), suffix.size(), suffix) == 0) {
            found.emplace_back(file.substr(0, file.size() - suffix.size()), entry.path());
        }
    }
    std::sort(found.begin(), found.end());
    return found;
}

/// The whole of the file at `path`, or nothing when it cannot be read.
inline std::optional<std::string> readFile(const std::filesystem::path &path) {
    std::ifstream in(path, std::ios::binary);
    if (!in.is_open()) {
        return std::nullopt;
    }
    return std::string((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
}

/// Whether `path` is the ids of invokes joined by `/`, each of them written.
inline bool isChildPath(const std::string &path) {
    return !path.empty() && path.front() != '/' && path.back() != '/' && path.find("//") == std::string::npos;
}

/// The inputs of the scenario `text` is, which `sce_build::run_trace` reads of reference: every
/// other member of the document is read there and stepped over here. An input with a member the
/// form does not have, or without one it has, is refused rather than replayed in part: nothing,
/// and `why` says what is wrong.
inline std::optional<std::vector<Input>> readInputs(const std::string &text, std::string &why) {
    const nlohmann::json document = nlohmann::json::parse(text, nullptr, false);
    if (document.is_discarded() || !document.is_object()) {
        why = "it is no JSON object";
        return std::nullopt;
    }
    std::vector<Input> inputs;
    const auto listed = document.find("inputs");
    if (listed == document.end()) {
        return inputs;
    }
    if (!listed->is_array()) {
        why = "`inputs` is no array";
        return std::nullopt;
    }
    for (const nlohmann::json &input : *listed) {
        const std::string at = "inputs[" + std::to_string(inputs.size()) + "]";
        if (!input.is_object() || input.size() != (input.contains("invoke") ? 5U : 4U) || !input.contains("kind") ||
            !input.contains("after") || !input.contains("event") || !input.contains("data")) {
            why = at + " is not an object of a `kind`, an `after`, an `event` and a `data`, and an `invoke` where it "
                       "came to a child";
            return std::nullopt;
        }
        const nlohmann::json &kind = input.at("kind");
        const nlohmann::json &after = input.at("after");
        const nlohmann::json &event = input.at("event");
        const nlohmann::json &data = input.at("data");
        if (!kind.is_string() || !after.is_number_unsigned() || !event.is_string()) {
            why = at + " has a member of another type than the form's";
            return std::nullopt;
        }
        Input read;
        const std::string named = kind.get<std::string>();
        if (named == "arrive") {
            read.kind = InputKind::Arrive;
        } else if (named == "due") {
            read.kind = InputKind::Due;
        } else {
            why = at + " is of the kind '" + named + "', which the form does not have";
            return std::nullopt;
        }
        read.after = after.get<std::size_t>();
        read.event = event.get<std::string>();
        if (!data.is_null()) {
            read.data = data.dump();
        }
        if (const auto invoke = input.find("invoke"); invoke != input.end()) {
            if (read.kind != InputKind::Arrive || !invoke->is_string() || !isChildPath(invoke->get<std::string>())) {
                why = at + " is of the kind '" + named + "' and names the child " + invoke->dump() +
                      ", and an event from outside names one by the ids of its invokes";
                return std::nullopt;
            }
            read.child = invoke->get<std::string>();
        }
        inputs.push_back(std::move(read));
    }
    return inputs;
}

/// Give a `Machine` `inputs`, on a manual clock, each one that names a child by way of the child's
/// router, and write the run its trace port is told into `text`, in the run trace format.
template <typename Machine> void replay(const std::string &name, const std::vector<Input> &inputs, std::string &text) {
    // Before the machine, so a port the machine tells as it goes away still has its trace.
    ::SCE::Core::RunTrace trace;
    // The sends the children make reach nobody, as the model's sends to a peer leave it.
    const ::SCE::Scenario::ChildRouters<> children(std::make_shared<nlohmann::json>(nlohmann::json::array()));
    Machine sm;
    if constexpr (Machine::PolicyType::NEEDS_SCRIPT_ENGINE) {
        // Aliasing constructor + no-op deleter: the engine's lifetime is the
        // ScriptEngineProvider singleton's, and the shared_ptr is a view of it.
        sm.setScriptEngine(std::shared_ptr<::SCE::IScriptEngine>(&::SCE::ScriptEngineProvider::getScriptEngine(),
                                                                 [](::SCE::IScriptEngine *) {}));
    }
    // Before the start: the entry configuration's `<onentry>` may arm a delayed send.
    sm.setClock(std::make_shared<::SCE::ManualClock>(0));
    sm.setTracePort([&trace](const ::SCE::Core::TraceStep &step) { trace.push(step); });
    sm.registerChildMeshRouters(children.factory());
    ASSERT_EQ(sm.initialize(), std::nullopt) << name << ": the machine did not start";
    for (const Input &input : inputs) {
        const std::size_t told = trace.steps().size();
        ASSERT_GE(told, input.after) << name << ": the machine took " << told << " steps, and the model " << input.after
                                     << " before `" << input.event << "` came";
        if (input.kind == InputKind::Arrive) {
            // docs/adr/0156, D17: the event carries the data the scenario gives it; one
            // that carries none is given none.
            if (input.child.empty()) {
                sm.raiseExternal(input.event, input.data);
            } else {
                ASSERT_TRUE(children.deliver(input.child, input.event, input.data))
                    << name << ": no child of `" << input.child << "` is running to be sent `" << input.event << "`";
            }
            ::SCE::Scenario::settleRounds(sm);
        } else if (const auto wait = sm.timeUntilNextScheduled(); wait.has_value()) {
            // A send comes due; none pending means it came due with an earlier
            // one of its deadline, and the steps compared say whether it did.
            sm.advanceTimeMs(static_cast<std::uint64_t>(wait->count()));
        }
    }
    text = trace.toJson();
}

/// Hold `text` to the recorded run at `path`, or record it again when `UPDATE_EXPECT` is set.
inline void holdsToTheRecordedRun(const std::filesystem::path &path, const std::string &text,
                                  const std::string &recordWith) {
    if (std::getenv("UPDATE_EXPECT") != nullptr) {
        std::ofstream out(path, std::ios::binary | std::ios::trunc);
        out << text;
        out.close();
        ASSERT_TRUE(out.good()) << path.string() << " was not written whole";
        return;
    }
    const std::optional<std::string> recorded = readFile(path);
    ASSERT_TRUE(recorded.has_value()) << path.string() << " cannot be read: record it with 'UPDATE_EXPECT=1 ctest -R "
                                      << recordWith << "'";
    EXPECT_EQ(*recorded, text) << "the run of " << path.string() << " is not the recorded one the replay judge reads";
}

/// Replay each scenario in `dir` on a `Machine` and hold its run to the recorded one; `writer` names how
/// the scenarios are written, and `recordWith` is the `ctest -R` pattern of the program that records the
/// runs.
template <typename Machine>
void eachScenarioIsItsRun(const std::filesystem::path &dir, const std::string &writer, const std::string &recordWith) {
    static_assert(Machine::HAS_TRACE_PORT, "this program is built with SCE_TRACE_PORT=1");
    ASSERT_TRUE(std::filesystem::is_directory(dir))
        << dir.string() << " is no directory: write the scenarios with " << writer;
    const auto found = scenarios(dir);
    ASSERT_FALSE(found.empty()) << dir.string() << " holds no scenario: write them with " << writer;
    for (const auto &[name, path] : found) {
        SCOPED_TRACE(name);
        const std::optional<std::string> text = readFile(path);
        ASSERT_TRUE(text.has_value()) << path.string() << " cannot be read";
        std::string why;
        const std::optional<std::vector<Input>> inputs = readInputs(*text, why);
        ASSERT_TRUE(inputs.has_value()) << "the inputs of " << path.string() << " are not read: " << why;
        std::string run;
        replay<Machine>(name, *inputs, run);
        if (::testing::Test::HasFatalFailure()) {
            return;
        }
        holdsToTheRecordedRun(dir / (name + ".cpp.json"), run, recordWith);
        if (::testing::Test::HasFatalFailure()) {
            return;
        }
    }
}

}  // namespace SCE::Tests::ScenarioReplay
