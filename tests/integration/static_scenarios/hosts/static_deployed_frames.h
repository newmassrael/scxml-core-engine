// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The host `static_deployed_frames` is replayed with: it reads the scenario's `deployment`, the
// configuration a host reads from a file, with the machine's own reader (docs/adr/0109, D12), and
// records what the machine asked of it, by the name the document gives the action. The machine
// states a duty (docs/adr/0038) and this host only records, so it says it simulates and the machine
// is built through the opt-in. A frame the duty is handed is written as the machine's wire writes a
// byte string (integration/ScenarioBytes.h), the text of its bytes, as the scenario's `{"hex": ...}`
// is read.

#pragma once

#include "integration/ScenarioBytes.h"
#include "integration/static_scenarios/StaticScenarioReplay.h"
#include "runtime/SimulatedHost.h"
#include "static_deployed_frames_sm.h"
#include <cstdint>
#include <cstdio>
#include <memory>
#include <optional>
#include <string>
#include <utility>

namespace SCE::Tests::StaticScenario {

struct FramesHost : ::SCE::Generated::static_deployed_frames::StaticDeployedFramesActions {
    ::SCE::ActionRealization realization() const override {
        return ::SCE::ActionRealization::Simulates;
    }

    void txFrame(::SCE::Forge::Span<const std::uint8_t> frame) override {
        const AllocationsOf recording(Side::Host);
        std::string digits;
        for (const std::uint8_t byte : frame) {
            char pair[3];
            (void)std::snprintf(pair, sizeof(pair), "%02x", static_cast<unsigned>(byte));
            digits += pair;
        }
        calls.push_back({{"action", "txFrame"}, {"args", json::array({::SCE::Tests::Scenario::wireText(digits)})}});
    }

    void stopTx() override {
        const AllocationsOf recording(Side::Host);
        calls.push_back({{"action", "stopTx"}, {"args", json::array()}});
    }

    /// The calls made since this was last called, and forgets them.
    json take() {
        return std::exchange(calls, json::array());
    }

    json calls = json::array();
};

template <> struct ScenarioHosts<::SCE::Generated::static_deployed_frames::static_deployed_frames> {
    using Machine = ::SCE::Generated::static_deployed_frames::static_deployed_frames;
    using Deployment = ::SCE::Generated::static_deployed_frames::static_deployed_framesDeployment;

    void deploy(const json &deployment) {
        const ::SCE::Common::EventPayloadRefusal refusal = Deployment::read(deployment.dump(), values);
        EXPECT_TRUE(refusal.empty()) << "the scenario's deployment is no configuration of the machine: "
                                     << refusal.reason();
    }

    std::unique_ptr<Machine> make() {
        return std::make_unique<Machine>(values, host, ::SCE::SimulatedHost::Accept);
    }

    std::optional<json> hostCalls() {
        return host.take();
    }

    std::optional<json> childHosts() {
        return std::nullopt;
    }

    Deployment values;
    FramesHost host;
};

}  // namespace SCE::Tests::StaticScenario
