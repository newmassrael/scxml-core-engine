# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# What a build of this package has to refuse (docs/adr/0238, D2, order step 6).
# scripts/smoke_bazel_consumer.sh appends this file to the package's BUILD file once the
# program has run, so each target stands beside the libraries it names, where a
# library is hidden from no target but by the rule that made it.

# Written by hand over the machine, over the unit it is compiled from, and over the
# body: none of them is visible to it.
filegroup(
    name = "machine_by_hand",
    srcs = [":kiosk"],
)

filegroup(
    name = "unit_by_hand",
    srcs = [":kiosk_generation"],
)

filegroup(
    name = "body_by_hand",
    srcs = [":cups"],
)

# The statechart that calls the seam, with no library of the seam named: its generation
# is given no document of it, though one stands beside the statechart.
sce_generated_library(
    name = "seam_undeclared",
    statechart = "documents/kiosk.scxml",
)
