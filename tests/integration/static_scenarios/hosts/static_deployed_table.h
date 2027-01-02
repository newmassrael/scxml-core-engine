// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The host `static_deployed_table` is replayed with (docs/adr/0109, D12): it reads the scenario's
// `deployment`, a table of rows, with the machine's own reader, as a host reads a configuration
// file, and builds every machine it makes from the table that reader gives, a restored one too,
// since a saved state holds no row of it. A configuration the reader refuses fails the scenario
// with the reader's reason, and the machine is then built from a table nobody gave.

#pragma once

#include "integration/static_scenarios/StaticScenarioReplay.h"
#include "static_deployed_table_sm.h"
#include <memory>
#include <string>

namespace SCE::Tests::StaticScenario {

template <> struct ScenarioHosts<::SCE::Generated::static_deployed_table::static_deployed_table> {
    using Machine = ::SCE::Generated::static_deployed_table::static_deployed_table;
    using Deployment = ::SCE::Generated::static_deployed_table::static_deployed_tableDeployment;

    std::string deploy(const json &deployment) {
        const auto refusal = Deployment::read(deployment.dump(), values);
        return refusal.reason();
    }

    std::unique_ptr<Machine> make() {
        return std::make_unique<Machine>(values);
    }

    Deployment values;
};

}  // namespace SCE::Tests::StaticScenario
