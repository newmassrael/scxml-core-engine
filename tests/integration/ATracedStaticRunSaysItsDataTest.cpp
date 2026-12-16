// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the trace port of a sce-static machine says of the data at each step
// (docs/adr/0156, D17), on the C++ lane. The twin of the Rust lane's
// the_trace_port_says_the_datamodel_and_the_calls_of_each_step
// (backends/rust/tests/tests/static_datamodel.rs), of the C11 lane's
// c11_integration_traced_static_run and of the Go lane's
// TestATracedStaticRunSaysItsData, on the same document and the same events, so
// the lanes are held to one text of each step. It holds:
//
//   * each step's variables, in the form a saved state writes them, an absent
//     optional as null;
//   * each step's calls, each act by its name with its arguments in that form,
//     told once and of the step that made it;
//   * every call still reaches the host, with the arguments the machine
//     computed, and a cleared port gives the machine its host back.
//
// This program builds the machine with `SCE_TRACE_PORT=1` (tests/CMakeLists.txt);
// static_datamodel_generated_cpp_test builds the same machine with nothing set.
//
// Fixture: sce-build/tests/fixtures/static_datamodel/static_host_call.scxml

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include <gtest/gtest.h>

#include "core/TracePort.h"
#include "static_host_call_sm.h"
#include "static_host_call_sm_saved.h"

namespace SCE::Tests {
namespace {

namespace Hc = ::SCE::Generated::static_host_call;
using ::SCE::Core::TraceStep;

static_assert(Hc::static_host_call::HAS_TRACE_PORT,
              "this program is built with SCE_TRACE_PORT=1 (tests/CMakeLists.txt)");

/// What a host recorded of the calls a machine handed it, as `(value...)` text.
using Calls = std::vector<std::string>;

struct HandedHost : Hc::StaticHostCallActions {
    Calls calls;

    void showAttempts(uint32_t count, bool exhausted) override {
        calls.push_back(std::to_string(count) + (exhausted ? ",true" : ",false"));
    }

    void showDue(std::optional<int32_t> day, std::optional<bool> urgent) override {
        const std::string dayText = day.has_value() ? std::to_string(*day) : std::string("none");
        const std::string urgentText = urgent.has_value() ? (*urgent ? "true" : "false") : "none";
        calls.push_back(dayText + "," + urgentText);
    }
};

// Each step of a traced run of static_host_call says the variables it left and the
// calls of the host it made, and the host is handed every call. Turns red if a step
// says no datamodel or another form of it, a call is told twice, of another step or
// not at all, an argument is told in another form, or the host the machine calls in
// place of its own does not hand a call on.
TEST(ATracedStaticRunSaysItsData, EachStepSaysTheVariablesItLeftAndTheCallsItMade) {
    HandedHost host;
    Hc::static_host_call machine(host);
    std::vector<std::string> told;
    machine.setTracePort([&told](const TraceStep &step) { told.push_back(step.toJson()); });
    ASSERT_EQ(machine.initialize(), std::nullopt);
    for (const char *event : {"plan", "retry"}) {
        machine.raiseExternal(event);
        machine.step();
    }

    const std::vector<std::string> want = {
        R"({"kind": "start", "entered": ["idle"], "configuration": ["idle"], )"
        R"("datamodel": {"attempts":0,"due":null,"urgent":null}, )"
        R"("called": [{"name": "showAttempts", "arguments": {"count":0,"exhausted":false}}]})",
        R"({"kind": "external", "event": "plan", "data": null, "fired": [{"source": "idle", "index": 1}], )"
        R"("exited": [], "entered": [], "configuration": ["idle"], )"
        R"("datamodel": {"attempts":0,"due":7,"urgent":null}, )"
        R"("called": [{"name": "showDue", "arguments": {"day":7,"urgent":null}}]})",
        R"({"kind": "external", "event": "retry", "data": null, "fired": [{"source": "idle", "index": 0}], )"
        R"("exited": ["idle"], "entered": ["idle"], "configuration": ["idle"], )"
        R"("datamodel": {"attempts":1,"due":7,"urgent":null}, )"
        R"("called": [{"name": "showAttempts", "arguments": {"count":1,"exhausted":false}}]})",
    };
    EXPECT_EQ(told, want);
    Calls handed = {"0,false", "7,none", "1,false"};
    EXPECT_EQ(host.calls, handed);

    // A cleared port gives the machine its host back: the host is still handed each
    // call, and no step is told.
    machine.clearTracePort();
    machine.raiseExternal("escalate");
    machine.step();
    EXPECT_EQ(told.size(), want.size()) << "a cleared port is told nothing";
    handed.push_back("7,true");
    EXPECT_EQ(host.calls, handed);
}

}  // namespace
}  // namespace SCE::Tests
