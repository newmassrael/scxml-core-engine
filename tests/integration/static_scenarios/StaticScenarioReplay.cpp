// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The part of the suite's replay that no machine's type reaches, compiled once for every machine's
// unit (StaticScenarioReplay.h says what the replay is).

#include "integration/static_scenarios/StaticScenarioReplay.h"

#include <filesystem>
#include <fstream>
#include <sstream>

#ifndef SCE_PROJECT_ROOT
#error "SCE_PROJECT_ROOT names the repository root; the build defines it"
#endif

namespace SCE::Tests::StaticScenario {

std::string readScenarioText(const std::string &scenario) {
    const auto path = std::filesystem::path(SCE_PROJECT_ROOT) / "sce-build/tests/fixtures/static_datamodel/scenarios" /
                      (scenario + ".json");
    std::ifstream in(path);
    EXPECT_TRUE(in.is_open()) << "not readable: " << path;
    std::ostringstream text;
    text << in.rdbuf();
    return text.str();
}

}  // namespace SCE::Tests::StaticScenario
