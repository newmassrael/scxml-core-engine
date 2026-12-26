# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `formal-symbolic`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The symbolic runs of docs/formal/models.json under Apalache (docs/adr/0156,
# D17), which formal-models judged in its parts until a symbolic run at its
# bound took longer than a part may run. The judge is
# `sce-codegen formal models --units symbolic` (docs/adr/0146); formal-models
# judges the rest with `--units runs`.
#
# `ci_only`: a symbolic run is the solver's at its bound, up to an hour and a
# half, and a push has five minutes for everything.
{
    "workflows": ["formal-symbolic.yml"],
    "runner_workflow": True,
    # The judge is `target/debug/sce-codegen formal` (docs/adr/0146).
    "deps": ["codegen-build"],
    # Runs in the host image (tools/ci-images/host, docs/adr/0145): libxml2 the
    # generator builds with, and curl and unzip, which `sce-codegen formal
    # install` fetches and unpacks the pinned Java runtime, TLC and Apalache with.
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # One symbolic run a part when SCE_FORMAL_SYMBOLIC_SHARD names `k/N` with
    # as many parts as runs (`shard_runs` in sce-build/crates/formal/src/formal/models.rs over
    # `Units::Symbolic`, each run weighing one). A plan makes one unit per part
    # (`shard_count`), read from the lane's nine jobs.
    "shard_env": "SCE_FORMAL_SYMBOLIC_SHARD",
    # The manifest, the models and their configurations are docs/formal's; the
    # judge, its pins and the writer of Apalache's runs are sce-build's.
    "extra": ["docs/formal/**", "sce-build/crates/formal/**", "sce-build/crates/facade/formal/**",
              "tools/formal/**"],
    "ci_only": "Each symbolic run is Apalache's search at its bound, one solver "
               "on one core: measured 2026-12-04 on a build machine, about 95 "
               "minutes for W3CTest388Flat, 30 for W3CTest570Flat, under 10 for "
               "W3CTest403cFlat and under one for ExitMomentFlat (DoorFlat not "
               "measured yet), where a push "
               "has five for everything. formal-symbolic.yml runs it, one job per "
               "symbolic run, on every change to a model or its judge.",
    # Not timed as a gate yet: the sum of the four runs Apalache took on a
    # build machine (2026-12-04), one core each, about 136 minutes, beside the
    # generator's build of `codegen-build` and the installs, which a cached
    # home makes seconds. A unit of one part is that of its own run, the
    # longest about 95 minutes. Its first run reads it
    # (UNMEASURED_COST_CEILING in gate_registry.py).
    "cost_s": 8160,
    "summary": "symbolic runs of the TLA+ models under Apalache, to the depth TLC found",
    # Apalache answers one way for one input: the module, the configuration,
    # the depth the manifest records and the pinned tool.
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    # Not measured: the figure formal-models declares for the same judge,
    # whose Apalache runs these were until they left it.
    "peak_gb": 8,
    # Apalache is one process whose solver keeps one core busy, and no run of
    # TLC is searched here (`--workers 1` in scripts/gates/formal-symbolic.sh).
    "parallelism": PARALLELISM_SCRIPT,
}
