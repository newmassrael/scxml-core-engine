# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `formal-parse`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Every module the runs of formal-models read, read by SANY alone and no run
# made (`sce-codegen formal models --units parse`, docs/adr/0146). formal-models
# is `ci_only`, audited after landing, and a module TLC cannot parse fails every
# run of it: Values.tla reached main so on 2026-12-04 and on 2026-12-08, and only
# hosted CI's run of main said so, as one red among the reds the lane already
# carried. Reading the modules is seconds, so a push judges it before landing.
{
    "workflows": ["formal-models.yml"],
    "runner_workflow": True,
    # The judge is `target/debug/sce-codegen formal` (docs/adr/0146).
    "deps": ["codegen-build"],
    # Runs in the host image (tools/ci-images/host, docs/adr/0145), as
    # formal-models does: libxml2 the generator builds with, and curl and unzip,
    # which `sce-codegen formal install` fetches and unpacks the pinned tools with.
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # What a run of formal-models reads of a module: the modules of docs/formal
    # and of the fixture manifests it judges, and the semantics, the runner and
    # the pins of the judge (sce-build/src/formal).
    "extra": ["docs/formal/**", "sce-build/src/formal/**",
              "sce-build/tests/fixtures/formal_consumer/**",
              "sce-build/tests/fixtures/formal_theorems/**",
              "sce-build/tests/fixtures/formal_houdini/**"],
    # Not timed as a gate yet: SANY read the 82 modules of docs/formal, one
    # process each and eight at once, in 5 s on a developer's machine
    # (2026-12-09, TLC 1.7.4), and the fixtures hold a few modules each; the
    # tools are fetched once into the image's home. Its first run reads it
    # (UNMEASURED_COST_CEILING in gate_registry.py).
    "cost_s": 15,
    "summary": "every TLA+ module the formal models read is parsed by SANY",
    # SANY reads the staged modules and nothing else, with the tools the pins
    # in the tree admit, so one tree gives one answer.
    "cache": True,
    "inputs": None,
    "commits": [],
    # Eight virtual machines at once, each given a share of the unit's memory
    # (`parse_modules` in sce-build/src/formal/models.rs).
    "peak_gb": 4,
    # One SANY process per module, as many at once as the unit's processors
    # (`--workers` from `sce_build_jobs` in scripts/gates/formal-parse.sh).
    "parallelism": PARALLELISM_COMPILE,
}
