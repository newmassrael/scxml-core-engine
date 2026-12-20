# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `cpp-thread-safe`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The only gate that configures SCE_THREAD_SAFE=ON. `EventQueueManager` takes
# its lock only under that definition, which the option makes PUBLIC on
# sce_base, and every other tree configures it OFF, so the four cases that race
# the queue from many threads were compiled by no build and run by none
# (tests/concurrency/EventQueueManagerThreadSafetyTest.cpp held them behind an
# `#ifdef`, with a case that skipped in their place). It configures the option
# with ThreadSanitizer in a tree of its own, registers the one test family that
# holds them, builds the one program and runs it.
#
# `cost_s` is an ESTIMATE, not a stopwatch reading, and the slug is absent
# from COST_MEASURED for that reason. It is `ecma262-lowered-cpp`'s 123s, the
# nearest gate: a kept tree of the main project scoped to one test family, one
# target built and one case run. This tree builds less (sce_base, GoogleTest
# and one test source), each unit slower under ThreadSanitizer. Time
# `scripts/gate cpp-thread-safe` on a build machine and date it here.
{
    "workflows": ["cpp-suite.yml"],
    "builds": ["main-tree"],
    "runner_workflow": True,
    "narrows": "the lane declares no `paths:` filter (cpp-suite.yml's deny "
               "list passes over documents alone), and what this gate reads "
               "is narrower than that catch-all: the root configure "
               "(`main-tree`), the test tree's CMake that registers the "
               "`thread_safe` family, and the two test sources it compiles.",
    "extra": ["tests/CMakeLists.txt", "tests/cmake/**",
              "tests/concurrency/EventQueueManagerThreadSafetyTest.cpp",
              "tests/concurrency/EventQueueManagerProcessAllTest.cpp"],
    "deps": ["codegen-build"],
    "ci_only": "it configures and builds a tree of its own from cold, "
               "since SCE_THREAD_SAFE is PUBLIC on sce_base and "
               "ThreadSanitizer is a setting of the whole program, so "
               "neither can share `build/`. cpp-suite.yml runs it, in a job "
               "beside the C++ suite's.",
    "cost_s": 123,
    "summary": "C++ event queue built with SCE_THREAD_SAFE, under ThreadSanitizer",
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
    "no_cache_reason": "samples thread interleavings: the cases race the "
                       "queue and ThreadSanitizer reports only the races the "
                       "run reached, so a pass is one draw and keeping it "
                       "would stop the drawing",
    # The whole tree, as `ecma262-lowered-cpp`'s: the root configure of the
    # test tree reads well outside its triggers, even scoped to one family.
    "inputs": None,
    "commits": [],
    "peak_gb": 5,
    "parallelism": PARALLELISM_COMPILE,
}
