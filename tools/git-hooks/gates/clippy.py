# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `clippy`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
{
    "workflows": ["clippy-check.yml"],
    "runner_workflow": True,
    # Lint is the fastest feedback a Rust change can get. It was measured
    # at 15s, 42s and 82s in one afternoon on this machine, which is also
    # the clearest single illustration of why the numbers here cannot be
    # trusted to a factor of two.
    #
    # Audited after landing (docs/adr/0196). It was judged by the landing
    # queue from 2026-11-20, after item 290 landed two `explicit_auto_deref`
    # errors and main stayed red until item 298, and it was the longest unit
    # of every judgment that reached a Rust file: 260s where the queue judges
    # it, 1621s once on a machine short of memory. The trade is the one the
    # owner chose on 2026-12-07: a lint red arrives on clippy-check.yml's run
    # of main and is repaid by a follow-up commit, and a session that wants
    # the verdict before landing runs `scripts/gate clippy` through bx.
    "ci_only": "260s where the landing queue judges it, over the landing's "
               "ceiling (docs/adr/0196). clippy-check.yml runs it on every "
               "push of main that changes Rust.",
    # 260s where the landing queue judges it: the median of its last ten
    # landing runs in the integrator's timings.tsv (2026-11-28), the seat the
    # budget bounds ("The push budget" in gate_registry.py). It read
    # 82s warm on a developer's tree.
    "cost_s": 260,
    "summary": "cargo clippy --workspace --all-targets",
    # The lint set moves with each stable release, which is why the plan
    # names the release in every unit's argv: a new one is a new key.
    "cache": True,
    "inputs": None,
    "whole_tree": "reads-at-run-time",
    "commits": [],
    "peak_gb": 5,
    "parallelism": PARALLELISM_COMPILE,
}
