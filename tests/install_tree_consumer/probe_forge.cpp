// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Consumer probe for the forge documents an installed SCE generates.
//
// CMakeLists.txt generates the standard algorithm sce:std/time/days_in_month.scxml
// with `sce_add_forge(... WITH_IMPORTS)`, through the INSTALLED SCECodegen.cmake
// and sce-codegen: one run writes days_in_month.h and the is_leap_year.h it
// includes, and the plan names both. The build fails if either header is not
// declared, and the run fails if the algorithm does not answer as its document
// says.

#include "days_in_month.h"

#include <cstdio>

int main() {
    namespace Generated = SCE::Generated::DaysInMonth;
    // February of a leap year, through the imported is_leap_year.
    const auto leap = Generated::days_in_month(2024, 2);
    const auto common = Generated::days_in_month(2023, 2);
    // A month outside 1..12 fails its precondition rather than answering.
    const auto none = Generated::days_in_month(2026, 13);

    if (!leap.ok() || leap.value() != 29 || !common.ok() || common.value() != 28 || none.ok() ||
        none.error() != SCE::Forge::AlgorithmError::Precondition) {
        std::fputs("probe_forge: days_in_month did not answer 29, 28 and a precondition for "
                   "(2024, 2), (2023, 2) and (2026, 13)\n",
                   stderr);
        return 1;
    }
    std::puts("probe_forge: forge documents generated with their imports built and ran against the "
              "installed SCE");
    return 0;
}
