// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A consumer of the replay library alone (scenario/Replay.h, docs/adr/0254, D8): no test framework, no
// `<filesystem>`, C++17. sce-build/tests/a_cpp_machine_replays_its_scenarios.rs generates the machines
// it names, compiles it with each toolchain of docs/adr/0233, D3 and runs it with the directory of the
// committed scenarios.

#include "static_counter_sm.h"
#include "static_counter_sm_saved.h"
#include "static_deployment_sm.h"
#include "static_deployment_sm_saved.h"
#include "static_lease_sm.h"
#include "static_lease_sm_saved.h"

#include "scenario/Replay.h"

#include <cstdint>
#include <cstdio>
#include <fstream>
#include <memory>
#include <sstream>
#include <string>
#include <utility>

namespace {

using Counter = ::SCE::Generated::static_counter::static_counter;
using Lease = ::SCE::Generated::static_lease::static_lease;
using Deployed = ::SCE::Generated::static_deployment::static_deployment;
using ::SCE::Scenario::json;

/// A host that records what it is asked and holds the input its machine declares.
struct LeaseHost {
    struct Actions : ::SCE::Generated::static_lease::StaticLeaseActions {
        json calls = json::array();
        std::uint64_t heard = 0;

        void hear() override {
            calls.push_back({{"action", "hear"}, {"args", json::array()}});
        }

        std::uint64_t heardMs() const override {
            return heard;
        }
    };

    std::unique_ptr<Lease> make() {
        return std::make_unique<Lease>(actions);
    }

    json hostCalls() {
        return std::exchange(actions.calls, json::array());
    }

    bool setInput(const std::string &name, const json &value) {
        if (name != "heard_ms") {
            return false;
        }
        actions.heard = value.get<std::uint64_t>();
        return true;
    }

    Actions actions;
};

/// A host that reads its machine's deployment with the machine's own reader.
struct DeployedHost {
    using Deployment = ::SCE::Generated::static_deployment::static_deploymentDeployment;

    std::string deploy(const json &deployment) {
        const auto refusal = Deployment::read(deployment.dump(), values);
        return refusal.reason();
    }

    std::unique_ptr<Deployed> make() {
        return std::make_unique<Deployed>(values);
    }

    Deployment values;
};

template <typename Machine, typename Hosts>
bool holds(const std::string &directory, const std::string &name, Hosts &hosts) {
    std::ifstream in(directory + "/" + name + ".json");
    if (!in.is_open()) {
        std::fprintf(stderr, "%s: not readable under %s\n", name.c_str(), directory.c_str());
        return false;
    }
    std::ostringstream text;
    text << in.rdbuf();
    const ::SCE::Scenario::Report report = ::SCE::Scenario::replay<Machine>(text.str(), hosts);
    if (!report.passed()) {
        std::fprintf(stderr, "%s:\n%s", name.c_str(), report.text().c_str());
    }
    return report.passed();
}

}  // namespace

int main(int argc, char **argv) {
    if (argc != 2) {
        std::fprintf(stderr, "usage: %s <directory of the scenarios>\n", argv[0]);
        return 2;
    }
    const std::string directory = argv[1];
    ::SCE::Scenario::MachineAlone<Counter> counter;
    LeaseHost lease;
    DeployedHost deployed;
    bool held = holds<Counter>(directory, "static_counter", counter);
    held = holds<Lease>(directory, "static_lease", lease) && held;
    held = holds<Deployed>(directory, "static_deployment", deployed) && held;
    // A replay that answered nothing for what differs would pass the three above and judge nothing.
    const ::SCE::Scenario::Report differs = ::SCE::Scenario::replay<Counter>(
        R"({"machine": "static_counter", "steps": [{"expect": {"variables": {"count": 7}}}]})");
    if (differs.passed()) {
        std::fprintf(stderr, "a variable that differs is not reported\n");
        held = false;
    }
    return held ? 0 : 1;
}
