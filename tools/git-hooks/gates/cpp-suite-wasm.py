# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `cpp-suite-wasm`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The emscripten tree, all of it: every target built, every registered
# ctest case run under Node. Measured 2026-11-05: the tree declared 388
# programs and the two gates above built three of them, and
# `integration_tests` could not build there at all.
#
# Its script runs one shard of the suite when SCE_CPP_SUITE_WASM_SHARD
# names `k/N`, as cpp-suite.yml's six jobs do (scripts/lib/ctest_shards.py
# plans the part and builds only what its tests run). No `shard_env`: the
# build machines run it whole, as they run `cpp-suite`.
#
# ⚠ `cost_s` is HALF a reading. The first run built the tree cold in 3328s
# on a hosted runner and failed seven links before ctest started, so the
# Node half is not in the figure; the arrival estimate it replaces, 2400s
# scaled from the `w3c-wasm` lane, was low by the build alone. The first
# green run reads the whole.
{
    "workflows": ["cpp-suite.yml"],
    "builds": ["main-tree"],
    "runner_workflow": True,
    "narrows": "the same catch-all reading as `cpp-suite`, whose "
               "WebAssembly half this is: it builds the whole emscripten "
               "tree, so its inputs are the engine, its tests, the CMake "
               "that registers them (the root list carries the WASM "
               "settings and says what the tree does not declare), the "
               "generator and its templates, and the documents.",
    # The emsdk pin the build machines install for it comes first.
    # Then what spreads the suite over the lane's shards and the reading of
    # the tree it plans from, which the gate script runs.
    "extra": ["scripts/install_emsdk.sh",
              "scripts/lib/ctest_shards.py",
              "scripts/lib/ctest_registered_commands.cmake",
              "sce/**", "tests/**", "cmake/**", "CMakeLists.txt",
              "resources/**", "integration_resources/**",
              # The wire schemas the C++ tests of the test profile's runtime hold
              # its names to, read at run time.
              "schemas/sce-test-log.v1.schema.json",
              "schemas/sce-test-trace.v1.schema.json",
              "schemas/sce-test-run-frame.v1.schema.json",
              "schemas/sce-test-run-request.v1.schema.json",
              "tools/codegen/templates/**", "sce-build/src/**", "sce-build/crates/**"],
    "deps": ["codegen-build"],
    "ci_only": "the whole emscripten tree, each suite linked with "
               "ASYNCIFY, and every case run under Node. Its first run "
               "(cpp-suite.yml run 41956988917, 2026-11-05) configured "
               "and built the tree cold in 3328s and stopped at seven "
               "links, so the figure is that build alone and the ctest "
               "half has no reading yet. It runs in the host image, which "
               "holds emsdk and which a push host is not required to "
               "start. cpp-suite.yml runs it in "
               "six shards beside the native suite "
               "(SCE_CPP_SUITE_WASM_SHARD).",
    "cost_s": 3328,
    "summary": "C++ ctest suite built with emscripten, every case under Node",
    # It runs in the host image wherever it runs (ADR 0145): the runner runs
    # `scripts/gate` inside the image its Containerfile addresses, so the
    # hosted lane, a build machine and a workstation judge it in one
    # environment, and no lane installs a package for it. A machine takes its
    # unit only where docker runs (`needs`).
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # What its lane sets for it, handed into the image (`container_env`):
    # a missing emsdk as a failure rather than a skip, and the part a
    # lane job runs.
    "container_env": ["SCE_REQUIRE_TOOLS", "SCE_CPP_SUITE_WASM_SHARD"],
    # The SDK and the Node it ships are the image's, at the release
    # scripts/install_emsdk.sh pins.
    "cache": True,
    "kept_only_from_a_landing": "it skips and exits 0 on a machine without "
                            "emsdk (`[platform.linux.tools.emsdk]`)",
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    "peak_gb": 5,
    "parallelism": PARALLELISM_COMPILE,
}
