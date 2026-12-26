// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The host `static_lease` is replayed with (docs/adr/0172, D1 to D4): it holds the
// instant its peer was last heard in its own row, `heard_ms`, which a scenario writes
// with no call into the machine and the machine reads as each turn opens, and it records
// the act the machine asks of it by the name the document gives it.

#pragma once

#include "integration/static_scenarios/StaticScenarioReplay.h"
#include "static_lease_sm.h"
#include <cstdint>
#include <optional>
#include <string>
#include <utility>

namespace SCE::Tests::StaticScenario {

template <> struct ScenarioHosts<::SCE::Generated::static_lease::static_lease> {
    using Machine = ::SCE::Generated::static_lease::static_lease;

    struct Host : ::SCE::Generated::static_lease::StaticLeaseActions {
        json calls = json::array();
        std::uint64_t heard = 0;

        void hear() override {
            const AllocationsOf recording(Side::Host);
            calls.push_back({{"action", "hear"}, {"args", json::array()}});
        }

        std::uint64_t heardMs() const override {
            return heard;
        }
    };

    std::unique_ptr<Machine> make() {
        return std::make_unique<Machine>(host);
    }

    std::optional<json> hostCalls() {
        return std::exchange(host.calls, json::array());
    }

    std::optional<json> childHosts() {
        return std::nullopt;
    }

    bool setInput(const std::string &name, const json &value) {
        if (name != "heard_ms") {
            return false;
        }
        host.heard = value.get<std::uint64_t>();
        return true;
    }

    Host host;
};

}  // namespace SCE::Tests::StaticScenario
