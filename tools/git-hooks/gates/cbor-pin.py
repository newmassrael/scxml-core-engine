# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `cbor-pin`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Every backend's CBOR encode still writes the bytes tests/forge/cbor_pin/
# captured.json pins (docs/adr/0101, Landing order step 0 and section 8.3):
# scripts/capture_cbor_pin.sh, the run of the bx action `capture-cbor-pin`,
# then the pin held to what it was before the run
# (scripts/gates/cbor-pin.sh says why both).
#
# The action stays where an author runs it to pin a new case; this gate is
# where the pin is checked. Until 2026-12-16 the landing queue's derive ran
# the action on every candidate its inputs reached, a check standing in the
# path of every landing (docs/adr/0097, the amendment of 2026-12-16).
{
    "workflows": ["cbor-pin.yml"],
    "runner_workflow": True,
    "deps": ["codegen-build"],
    # Runs in the host image (tools/ci-images/host, docs/adr/0145), which holds
    # every toolchain the seven drivers build with: the C and C++ compilers,
    # Go, the JDK Gradle runs on, Python and Swift, beside the pinned Rust the
    # runner mounts.
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    "ci_only": "14 and 32 minutes where the landing queue ran it as the "
               "action capture-cbor-pin (2026-12-16), seven backends' builds "
               "that no push budget holds beside the rest; cbor-pin.yml runs "
               "it after landing.",
    # The worse of the two runs of the action measured in the landing queue's
    # derive on 2026-12-16, 14 and 32 minutes, on a build machine. Not yet
    # measured as a gate.
    "cost_s": 1920,
    "summary": "every backend's CBOR encode writes the pinned bytes",
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    "peak_gb": 5,
    "parallelism": PARALLELISM_COMPILE,
}
