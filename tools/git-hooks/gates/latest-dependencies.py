# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `latest-dependencies`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The workspace against the newest release of each dependency its manifests
# admit, where every other gate builds against Cargo.lock (docs/adr/0053, the
# amendment of 2026-12-07; scripts/gates/latest-dependencies.sh says what it
# builds and runs).
{
    "workflows": ["latest-dependencies.yml"],
    "runner_workflow": True,
    # Its verdict moves with the registry, not with a change: a release
    # published today turns it red on a tree nobody touched, so it judges no
    # push and no landing. The workflow runs it on a schedule and when a
    # manifest changes.
    "ci_only": "its verdict is the registry's state the day it runs, not a "
               "function of the change: latest-dependencies.yml runs it on a "
               "schedule and on every change to a Cargo.toml.",
    # Not measured: it builds every target of the workspace in a target
    # directory of its own, which no other gate shares, so it is priced at
    # the cold build of the clippy sweep over the same targets plus the
    # unit tests. A first run's figure replaces it.
    "cost_s": 900,
    "summary": "the workspace builds and passes its unit tests against the "
               "newest compatible dependencies",
    "cache": False,
    "no_cache_reason": "reads the crates.io index at run time (`cargo update`), "
                       "so the same tree can be judged differently on another day",
    "inputs": None,
    "commits": [],
    "peak_gb": 5,
    "parallelism": PARALLELISM_COMPILE,
}
