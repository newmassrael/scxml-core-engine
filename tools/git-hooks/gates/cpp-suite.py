# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `cpp-suite`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The other half of the main tree's ctest partition, and the half nothing
# ran. Measured 2026-08-12 with a logging shim in place of `ctest` during a
# full `scripts/gate --all`: 28 gates passed and the only runs against this
# build were `w3c-c11`'s two. 159 of 382 registered cases — every `mesh_*`
# case and every C++ unit suite — were executed by no gate and by no
# workflow, since none configures the main tree.
{
    "workflows": ["cpp-suite.yml"],
    "builds": ["main-tree"],
    "runner_workflow": True,
    "narrows": "the lane declares no `paths:` ALLOW filter, for the same "
               "reason `w3c-cpp`'s does not: that is a statement about a "
               "runner paid by the minute, not about what the suite "
               "reads. This one builds the whole C++ tree, so its real "
               "inputs are the engine, its tests, the mesh sources and "
               "the CMake definitions that register them. Since "
               "2026-08-29 it DOES declare a `paths-ignore:` deny list "
               "(docs/**, **/*.md, .claude/**), which narrows nothing "
               "this table claims: a deny list still starts the lane for "
               "every path it does not name, so the catch-all reading "
               "above holds. What the deny list changes is per-change "
               "delegation, and `ci_owed` is where that is read.",
    # The transport SDKs' pin comes first: the build machines install them
    # with that script (`[platform.linux.tools.mesh-transports]`). Then
    # what spreads the suite over the lane's shards (`SCE_CTEST_SHARD`)
    # and the reading of the tree it plans from, which the gate script
    # runs, and the report of where the build's time went.
    "extra": ["scripts/install_mesh_transports.sh",
              "scripts/lib/ctest_shards.py",
              "scripts/lib/ctest_registered_commands.cmake",
              "scripts/lib/build_time_report.py",
              # The renderer the test tree's default `generate_test_list`
              # target runs (tests/w3c/W3CPrograms.cmake), which a build of
              # the native tree runs whenever it or the registry is newer than
              # its output.
              "tools/generate_test_list.py",
              "sce/**", "tests/**", "cmake/**", "CMakeLists.txt",
              # The list of the Mesh documents sce/CMakeLists.txt generates.
              "tools/codegen/trees/mesh-cpp.toml",
              "examples/**", "resources/**", "tools/codegen/templates/**",
              "sce-build/src/**", "sce-build/crates/**",
              # The union documents every algorithm lane is held to, which
              # the Interpreter's lowered-algorithm test lowers and runs
              # (AnAlgorithmRunsLoweredUnderTheInterpreterTest.cpp).
              "sce-build/tests/fixtures/union/**",
              # The algorithms the catalog names in the statechart
              # fixtures (a map an algorithm is lent, docs/adr/0108 step
              # 7b), which the same test lowers and runs, and the
              # statecharts AStaticDatamodelRunsLoweredUnderTheInterpreter
              # Test lowers beside them.
              "sce-build/tests/fixtures/static_datamodel/**",
              # The placard of the properties judge's fixtures, which the
              # build generates, and the scenarios of its child with the C++
              # lane's recorded runs of them, which
              # static_datamodel_trace_port_cpp_test replays and holds its
              # runs to at run time (docs/adr/0261, D5).
              "sce-build/tests/fixtures/formal_properties/**",
              # The test profile's documents the build generates the
              # suites from, their traces and their expected logs, which
              # ATestSuiteRunsEndToEndTest and
              # ACorpusSuiteReplaysToItsExpectedLogsTest read at run time.
              "sce-build/tests/fixtures/test_profile/**",
              # The documents of the corpus's orders_suite and
              # nested_suite, which the build generates.
              "sce-build/tests/fixtures/ttcn3_export/**",
              # The wire schemas the C++ tests of the test profile's runtime hold
              # its names to, read at run time.
              "schemas/sce-test-log.v1.schema.json",
              "schemas/sce-test-trace.v1.schema.json",
              "schemas/sce-test-run-frame.v1.schema.json",
              "schemas/sce-test-run-request.v1.schema.json",
              # The driver that holds the suites' programs to the exchanges of a
              # test manager (docs/adr/0247), and the exchanges, which it reads at
              # run time.
              "tools/test-run/hold_exchanges.py",
              "sce-build/tests/fixtures/test_run_exchanges/**",
              # The statecharts that call a seam and the seams they import,
              # which the build generates for AStatechartCallsASeamTest, with
              # the C runtimes the seams' C11 headers and their bodies are
              # compiled against (docs/adr/0170, the amendment for a C++
              # machine that calls a seam).
              "backends/rust/seam-conformance/documents/**",
              "backends/c/runtime/include/**",
              # The one engine every C11 machine runs on, which the C
              # runtime's header tier links (docs/adr/0224), so the build
              # compiles it wherever it links that tier.
              "backends/c/runtime/engine/**",
              "backends/c/forge-runtime/include/**",
              # The recorded runs of the C++ lane, which
              # static_datamodel_trace_port_cpp_test holds its traced
              # replays of the sce-static scenarios to at run time
              # (docs/adr/0156, D17). The lane's `paths-ignore` passes
              # over docs/**, so a change to them alone is a lapse
              # `ci_unowed` names.
              "docs/formal/traces/**"],
    "deps": ["codegen-build"],
    "ci_only": "110s building and running the whole C++ ctest tree. "
               "cpp-suite.yml runs it. Its `extra` list is wide on "
               "purpose — sce/**, tests/**, examples/** — so it was "
               "selected by most pushes, which is what made it a budget "
               "problem rather than an occasional one.",
    "cost_s": 110,
    "summary": "C++ ctest suite (engine + mesh), the non-c11 half",
    # It runs in the host image wherever it runs (ADR 0145): the runner runs
    # `scripts/gate` inside the image its Containerfile addresses, so the
    # hosted lane, a build machine and a workstation judge it in one
    # environment, and no lane installs a package for it. A machine takes its
    # unit only where docker runs (`needs`).
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # What its lane sets for it, handed into the image (`container_env`):
    # the part of the suite a lane job runs (its matrix shard; no
    # `shard_env`, so a plan runs the gate whole).
    "container_env": ["SCE_CTEST_SHARD"],
    # Its two-host mesh cases make, for each run, a user namespace and in it
    # the two network namespaces their parent and worker run on
    # (tests/mesh/run_two_host_fixture.sh), and Docker's default seccomp
    # profile refuses that to the unprivileged user the image runs as. So the
    # image starts with that profile and two rules more, `unshare` into a user
    # and a network namespace and `setns` into a network one
    # (`container_options` in gate_table.py); where a machine still refuses
    # the namespaces, the gate says it could not run those cases
    # (scripts/gates/cpp-suite.sh).
    "container_user_namespaces": True,
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    "peak_gb": 5,
    "parallelism": PARALLELISM_COMPILE,
}
