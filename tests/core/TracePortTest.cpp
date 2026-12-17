// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C++ trace port's recorder and the writer of the run trace format
// (docs/adr/0115, D4 and D8; core/TracePort.h), held to the cases of the Rust
// runtime's `trace_port` module and the C11 runtime's `c11_unit_trace_port`, so
// the lanes write one format in one layout: a lane's run of a document differs
// from another lane's, line for line, only where the runs do.

#include "core/TracePort.h"
#include "core/TraceData.h"

#include <gtest/gtest.h>
#include <optional>
#include <string>
#include <type_traits>
#include <vector>

namespace SCE::Tests {
namespace {

using ::SCE::Core::RunTrace;
using ::SCE::Core::TraceCall;
using ::SCE::Core::TraceFired;
using ::SCE::Core::TraceRecorder;
using ::SCE::Core::TraceStep;
using ::SCE::Core::TraceStepKind;

/// One step of each kind with every field filled, so what a kind writes is
/// what it says and not what happens to be empty.
TraceStep filledStep(TraceStepKind kind) {
    TraceStep told;
    told.kind = kind;
    told.event = std::string("go.on");
    told.fired = {TraceFired{"s0", 2}};
    told.exited = {"s01", "s0"};
    told.entered = {"s1"};
    told.configuration = {"s1"};
    told.outcome = "pass";
    told.data = std::string(R"({"n":1})");
    told.datamodel = std::string(R"({"x":1})");
    told.called = {TraceCall{"beep", std::string(R"({"n":2})")}, TraceCall{"reset", std::nullopt}};
    return told;
}

/// `filledStep` with nothing said of its data.
TraceStep bareStep(TraceStepKind kind) {
    TraceStep told = filledStep(kind);
    told.data.reset();
    told.datamodel.reset();
    told.called.clear();
    return told;
}

/// What the steps of `filledStep` say of their data, as the format writes it
/// (docs/adr/0156, D17).
const std::string SAID =
    R"(, "datamodel": {"x":1}, "called": [{"name": "beep", "arguments": {"n":2}}, {"name": "reset", "arguments": null}])";

std::vector<std::string> names(const std::vector<const char *> &list) {
    return std::vector<std::string>(list.begin(), list.end());
}

/// A policy written by hand declares no `TRACE_PORT`; one that declares it
/// says whether its machine tells a port.
struct NoSwitchPolicy {};

struct TracedPolicy {
    static constexpr bool TRACE_PORT = true;
};

struct UntracedPolicy {
    static constexpr bool TRACE_PORT = false;
};

/// A policy that declares each hook of the data a step says (docs/adr/0156, D17).
struct SaysDataPolicy {
    enum class Event { Go };

    std::optional<std::string> traceEventData(Event, const std::string &data) const {
        return ::SCE::Core::saidData(data);
    }

    std::optional<std::string> traceDatamodel() const {
        return std::nullopt;
    }

    void tellTraceCalls(::SCE::Core::TraceCallTeller) {}
};

}  // namespace

// The switch an engine reads, and what it holds for it: an engine whose machine
// tells no port holds an empty base, which costs it no byte.
TEST(TracePortTest, APolicyThatDeclaresNoSwitchTellsNoPortAndTheEngineHoldsNothingForIt) {
    static_assert(!::SCE::Core::TracePortTrait<NoSwitchPolicy>::value, "a hand-written policy tells no port");
    static_assert(!::SCE::Core::TracePortTrait<UntracedPolicy>::value, "a policy that is off tells no port");
    static_assert(::SCE::Core::TracePortTrait<TracedPolicy>::value, "a policy that is on tells its port");
    static_assert(std::is_empty_v<::SCE::Core::TracePortSlot<false>>, "an engine that tells no port holds nothing");
    static_assert(!std::is_empty_v<::SCE::Core::TracePortSlot<true>>, "an engine that tells a port holds a recorder");
    SUCCEED();
}

// Each kind writes the fields the format asks of it, in its order, the data of
// each step among them (docs/adr/0156, D17). Turns red if a field is dropped,
// moved, or written for a kind that has none.
TEST(TracePortTest, EachKindWritesTheFieldsTheFormatAsksOfIt) {
    EXPECT_EQ(filledStep(TraceStepKind::Start).toJson(),
              R"({"kind": "start", "entered": ["s1"], "configuration": ["s1"])" + SAID + "}");
    EXPECT_EQ(
        filledStep(TraceStepKind::Eventless).toJson(),
        R"({"kind": "eventless", "fired": [{"source": "s0", "index": 2}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"])" +
            SAID + "}");
    EXPECT_EQ(
        filledStep(TraceStepKind::Internal).toJson(),
        R"({"kind": "internal", "event": "go.on", "data": {"n":1}, "fired": [{"source": "s0", "index": 2}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"])" +
            SAID + "}");
    EXPECT_EQ(
        filledStep(TraceStepKind::External).toJson(),
        R"({"kind": "external", "event": "go.on", "data": {"n":1}, "fired": [{"source": "s0", "index": 2}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"])" +
            SAID + "}");
    EXPECT_EQ(filledStep(TraceStepKind::Stop).toJson(),
              R"({"kind": "stop", "exited": ["s01", "s0"], "outcome": "pass")" + SAID + "}");

    TraceStep unended = bareStep(TraceStepKind::Stop);
    unended.outcome = nullptr;
    EXPECT_EQ(unended.toJson(),
              R"({"kind": "stop", "exited": ["s01", "s0"], "outcome": null, "datamodel": null, "called": []})");
    EXPECT_EQ(
        bareStep(TraceStepKind::External).toJson(),
        R"({"kind": "external", "event": "go.on", "data": null, "fired": [{"source": "s0", "index": 2}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"], "datamodel": null, "called": []})");
}

TEST(TracePortTest, ATraceIsWrittenWithItsVersionAndLaneOneStepToALine) {
    RunTrace trace;
    EXPECT_EQ(trace.toJson(), "{\n  \"version\": 3,\n  \"lane\": \"cpp\",\n  \"steps\": []\n}\n");
    trace.push(bareStep(TraceStepKind::Start));
    trace.push(bareStep(TraceStepKind::Stop));
    EXPECT_EQ(trace.toJson(), "{\n  \"version\": 3,\n  \"lane\": \"cpp\",\n  \"steps\": [\n    "
                              "{\"kind\": \"start\", \"entered\": [\"s1\"], \"configuration\": [\"s1\"], "
                              "\"datamodel\": null, \"called\": []},\n    "
                              "{\"kind\": \"stop\", \"exited\": [\"s01\", \"s0\"], \"outcome\": \"pass\", "
                              "\"datamodel\": null, \"called\": []}\n  ]\n}\n");
    EXPECT_EQ(trace.steps().size(), 2u);
}

TEST(TracePortTest, ANameIsWrittenAsAJsonString) {
    TraceStep quoted = bareStep(TraceStepKind::Start);
    quoted.entered = {"a\"b\\c"};
    quoted.configuration.clear();
    EXPECT_EQ(quoted.toJson(),
              R"({"kind": "start", "entered": ["a\"b\\c"], "configuration": [], "datamodel": null, "called": []})");
}

// A recorder tells its port each step once the step ends, with what was added
// between, the calls the step made and the variables it left among them, and
// the configuration only of a step that leaves one.
TEST(TracePortTest, ARecorderTellsItsPortEachStepOnceItEnds) {
    std::vector<TraceStep> told;
    TraceRecorder recorder;
    recorder.set([&told](const TraceStep &step) { told.push_back(step); });

    recorder.begin(TraceStepKind::Internal, std::string("e"), std::string(R"({"n":3})"));
    EXPECT_TRUE(recorder.isOpen());
    recorder.fired("s0", 1);
    recorder.exited("s0");
    recorder.entered("s1");
    recorder.called("beep", std::string(R"({"n":2})"));
    recorder.called("reset", std::nullopt);
    EXPECT_TRUE(told.empty()) << "told only once it ends";
    recorder.end({"s1"}, "ignored", std::string(R"({"x":1})"));
    EXPECT_FALSE(recorder.isOpen());

    recorder.begin(TraceStepKind::Stop);
    recorder.exited("s1");
    recorder.end({"ignored"}, "pass");

    ASSERT_EQ(told.size(), 2u);
    EXPECT_EQ(told[0].kind, TraceStepKind::Internal);
    EXPECT_EQ(told[0].event, std::optional<std::string>("e"));
    ASSERT_EQ(told[0].fired.size(), 1u);
    EXPECT_EQ(told[0].fired[0], (TraceFired{"s0", 1}));
    EXPECT_EQ(names(told[0].exited), std::vector<std::string>{"s0"});
    EXPECT_EQ(names(told[0].entered), std::vector<std::string>{"s1"});
    EXPECT_EQ(names(told[0].configuration), std::vector<std::string>{"s1"});
    EXPECT_EQ(told[0].outcome, nullptr);
    EXPECT_EQ(told[0].data, std::optional<std::string>(R"({"n":3})"));
    EXPECT_EQ(told[0].datamodel, std::optional<std::string>(R"({"x":1})"));
    EXPECT_EQ(told[0].called,
              (std::vector<TraceCall>{TraceCall{"beep", std::string(R"({"n":2})")}, TraceCall{"reset", std::nullopt}}));

    EXPECT_EQ(told[1].kind, TraceStepKind::Stop);
    EXPECT_EQ(told[1].event, std::nullopt);
    EXPECT_TRUE(told[1].fired.empty());
    EXPECT_EQ(names(told[1].exited), std::vector<std::string>{"s1"});
    EXPECT_TRUE(told[1].entered.empty());
    EXPECT_TRUE(told[1].configuration.empty());
    ASSERT_NE(told[1].outcome, nullptr);
    EXPECT_EQ(std::string(told[1].outcome), "pass");
    EXPECT_EQ(told[1].data, std::nullopt);
    EXPECT_EQ(told[1].datamodel, std::nullopt);
    EXPECT_TRUE(told[1].called.empty());
}

// With no port set nothing is opened, and what the engine adds is kept nowhere;
// a cleared port is told nothing more.
TEST(TracePortTest, ARecorderWithNoPortKeepsNothing) {
    TraceRecorder recorder;
    EXPECT_FALSE(recorder.hasPort());
    recorder.begin(TraceStepKind::Start);
    EXPECT_FALSE(recorder.isOpen());
    recorder.entered("s0");
    recorder.called("beep", std::nullopt);
    recorder.end({"s0"}, nullptr);

    int told = 0;
    recorder.set([&told](const TraceStep &) { ++told; });
    EXPECT_TRUE(recorder.hasPort());
    recorder.begin(TraceStepKind::Start);
    recorder.clear();
    EXPECT_FALSE(recorder.hasPort());
    EXPECT_FALSE(recorder.isOpen());
    recorder.end({"s0"}, nullptr);
    EXPECT_EQ(told, 0);
}

// A step opened in place of one left open replaces it: what the first was told
// is no part of the second.
TEST(TracePortTest, AStepOpenedInPlaceOfAnOpenOneStartsEmpty) {
    std::vector<TraceStep> told;
    TraceRecorder recorder;
    recorder.set([&told](const TraceStep &step) { told.push_back(step); });
    recorder.begin(TraceStepKind::Eventless);
    recorder.exited("s0");
    recorder.begin(TraceStepKind::External, std::string("request.new"));
    recorder.entered("s2");
    recorder.end({"s2"}, nullptr);

    ASSERT_EQ(told.size(), 1u);
    EXPECT_EQ(told[0].kind, TraceStepKind::External);
    EXPECT_EQ(told[0].event, std::optional<std::string>("request.new"));
    EXPECT_TRUE(told[0].exited.empty());
    EXPECT_EQ(names(told[0].entered), std::vector<std::string>{"s2"});
}

// docs/adr/0156, D17: an event step says the data its delivery carried, the
// JSON written again as one compact value with each number in the spelling it
// came in, nothing for a delivery that carried nothing, and a text that is no
// JSON as the string it is. Turns red if the data are dropped, rewritten into
// another form, or guessed at.
TEST(TracePortTest, AnEventStepSaysTheDataItsDeliveryCarried) {
    EXPECT_EQ(::SCE::Core::saidData(R"({ "amount" : 200, "who": "a\u0062", "total": "18446744073709551615" })"),
              std::optional<std::string>(R"({"amount":200,"who":"ab","total":"18446744073709551615"})"));
    EXPECT_EQ(::SCE::Core::saidData(""), std::nullopt);
    EXPECT_EQ(::SCE::Core::saidData("not json"), std::optional<std::string>(R"("not json")"));
}

// A policy's hooks of the data a step says are each read where the policy
// declares one, and a policy written by hand declares none (docs/adr/0156, D17).
TEST(TracePortTest, APolicyThatDeclaresNoHookOfTheDataSaysNone) {
    static_assert(::SCE::Core::TraceEventDataTrait<SaysDataPolicy>::value, "a policy that says an event's data");
    static_assert(::SCE::Core::TraceDatamodelTrait<SaysDataPolicy>::value, "a policy that writes its variables");
    static_assert(::SCE::Core::TellTraceCallsTrait<SaysDataPolicy>::value, "a policy that tells its acts");
    static_assert(!::SCE::Core::TraceEventDataTrait<NoSwitchPolicy>::value, "a hand-written policy says no data");
    static_assert(!::SCE::Core::TraceDatamodelTrait<NoSwitchPolicy>::value, "a hand-written policy writes none");
    static_assert(!::SCE::Core::TellTraceCallsTrait<NoSwitchPolicy>::value, "a hand-written policy tells no act");
    SUCCEED();
}

}  // namespace SCE::Tests
