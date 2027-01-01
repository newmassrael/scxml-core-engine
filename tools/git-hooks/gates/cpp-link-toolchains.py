# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `cpp-link-toolchains`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# docs/adr/0233, D3: the generated C++ link machines, their drivers and the
# engine's compiled base they link, compiled at C++17 with every warning an
# error and run on GCC 8.3, GCC 9 and clang with libc++, by sce-build's
# `a_cpp_machine_runs_its_links_as_the_c11_machine_does` run once per
# toolchain, and `a_cpp_machine_replays_its_scenarios` (docs/adr/0254, D8),
# which compiles the replay library the same way. The workspace suite runs the same test on the image's own g++;
# no other gate compiles a generated machine with a toolchain older than the
# one SCE builds itself with, which is the toolchain a consumer meets first.
#
# ⚠ `cost_s` is an ESTIMATE, not a stopwatch reading, and the slug is absent
# from COST_MEASURED for that reason. Its parts: a build of sce-build's test
# with the generator (some three minutes cold, warm through the compile
# cache), then three runs of about a minute each, every run compiling the
# compiled base and the seven drivers. Time `scripts/gate cpp-link-toolchains`
# on a build host and date it here.
{
    "workflows": ["cpp-link-toolchains.yml"],
    "runner_workflow": True,
    # What cargo reads to build the test's generator, derived (see "What a
    # build reads").
    "builds": ["sce-codegen"],
    # What the test reads at run time beside what the build reads: itself and
    # the suites' shared support, the link documents and the C++ drivers, the
    # headers the machines and the drivers compile against, the engine's
    # compiled base and the list of its sources, the hosted atomics, the record
    # of the third-party sources the base compiles against and the module that
    # finds them, and the image whose toolchains it runs on. The workflow's
    # `paths:` lists every one, which `ci-only-coverage` holds.
    "extra": ["sce-build/tests/a_cpp_machine_runs_its_links_as_the_c11_machine_does.rs",
              "sce-build/tests/a_cpp_machine_replays_its_scenarios.rs",
              "tests/scenario_replay/**",
              "sce-build/tests/common/**", "sce-forge-goldens/Cargo.toml",
              "sce-repository-tests/Cargo.toml",
              "sce-repository-tests/src/**", "tests/link_cpp/**",
              "tests/forge/conformance/link_events/**", "sce/**",
              "backends/cpp/forge-runtime/include/**",
              "backends/c/runtime/include/**",
              "backends/c/forge-runtime/include/**",
              "backends/c/forge-runtime/tests/conformance/sce_atomic_host.c",
              "third_party/dependencies.json", "cmake/SCEThirdParty.cmake",
              "tools/ci-images/host/**"],
    # The host image (ADR 0145, family `host`), which carries the three
    # toolchains: GCC 8.3 copied from the official gcc:8.3.0 under
    # GCC_8_ROOT, g++-9 and clang-19 with libc++-19 from its archive. The
    # runner pulls the image its Containerfile's digest names and runs
    # `scripts/gate cpp-link-toolchains` inside it ("Gates that run in an
    # image" in tools/git-hooks/gate_registry.py).
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    "ci_only": "minutes long, estimated rather than measured: a build of "
               "sce-build's test and three runs of it, each compiling the "
               "engine's compiled base and seven C++ drivers. "
               "cpp-link-toolchains.yml runs it after landing.",
    "cost_s": 360,
    "summary": "C++ link machines and the replay library built and run on GCC 8.3, GCC 9 and clang with libc++ (ADR 0233)",
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    # Its build of the test compiles the generator from a target of its own
    # (`PEAK_GENERATOR_BUILD` in gate_table.py).
    "peak_gb": PEAK_GENERATOR_BUILD,
    "parallelism": PARALLELISM_COMPILE,
}
