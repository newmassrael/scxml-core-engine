# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `cpp-thread-safe-suites`, read by that slug
# alone ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The suites that run the engine across threads, in the configuration of
# `cpp-thread-safe` (SCE_THREAD_SAFE=ON, under ThreadSanitizer) and a tree of
# their own: the C++ W3C programs and the interactive suite (the ctest label
# `w3c_cpp`), the BasicHTTP processor's integration cases, whose skips
# under ThreadSanitizer are gone, and what a host reads of an Interpreter's
# run while another thread drives it. scripts/gates/cpp-thread-safe-suites.sh
# says why each and why not in `cpp-thread-safe`'s tree.
#
# `cost_s` is an ESTIMATE, not a stopwatch reading, and the slug is absent
# from COST_MEASURED for that reason: the 70.0 min median of w3c-tests.yml,
# whose six shards build and run the same label without ThreadSanitizer, the
# nearest lane. This gate builds the label whole and integration_tests, each
# unit slower under ThreadSanitizer, so the true figure may sit on either
# side. Time `scripts/gate cpp-thread-safe-suites` on a build machine and
# date it here.
{
    "workflows": ["cpp-thread-safe-suites.yml"],
    "builds": ["main-tree"],
    "runner_workflow": True,
    # What it builds and runs beyond the main tree's configure: the test
    # tree's CMake, the W3C programs and the interactive suite with the
    # fixtures and templates they are generated from (as `w3c-cpp` names
    # them), the integration sources and fixtures, and the planner the label
    # is built through.
    "extra": ["tests/CMakeLists.txt", "tests/cmake/**",
              # The renderer the test tree's default `generate_test_list`
              # target runs (tests/w3c/W3CPrograms.cmake), which a build of
              # the native tree runs whenever it or the registry is newer than
              # its output.
              "tools/generate_test_list.py",
              "tests/w3c/**", "tests/integration/**", "tests/mocks/**",
              "resources/**", "integration_resources/**",
              "tools/codegen/templates/**",
              "docs/formal/traces/**",
              "sce-build/tests/fixtures/formal_properties/**",
              "scripts/lib/ctest_shards.py",
              "scripts/lib/ctest_registered_commands.cmake"],
    "deps": ["codegen-build"],
    "ci_only": "it configures and builds a tree of its own from cold, the "
               "C++ W3C label and integration_tests compiled with "
               "ThreadSanitizer, far past the push budget. "
               "cpp-thread-safe-suites.yml runs it when what it reads "
               "changes, and daily, since each run is one more draw of the "
               "interleavings.",
    "cost_s": 4200,
    "summary": "C++ W3C, interactive and BasicHTTP integration suites with "
               "SCE_THREAD_SAFE, under ThreadSanitizer",
    # It runs in the host image wherever it runs (ADR 0145): the runner runs
    # `scripts/gate` inside the image its Containerfile addresses, so the
    # hosted lane, a build machine and a workstation judge it in one
    # environment, and no lane installs a package for it. A machine takes its
    # unit only where docker runs (`needs`).
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # Its ThreadSanitizer programs start with address randomisation off
    # (`sce_gate_tsan_start` in scripts/gates/lib.sh, `setarch -R`), which
    # Docker's default seccomp profile refuses: the image starts with that
    # profile and `personality` allowed for PER_LINUX | ADDR_NO_RANDOMIZE
    # alone (`container_options` in gate_table.py). Under the default no
    # hosted run could turn it off (five red jobs of 2026-12-20).
    "container_fixed_address_layout": True,
    "cache": False,
    "no_cache_reason": "samples thread interleavings: ThreadSanitizer reports "
                       "only the races the run reached, so a pass is one draw "
                       "and keeping it would stop the drawing",
    # The whole tree, as `cpp-thread-safe`'s: the root configure of the test
    # tree reads well outside its triggers.
    "inputs": None,
    "commits": [],
    "peak_gb": 8,
    "parallelism": PARALLELISM_COMPILE,
}
