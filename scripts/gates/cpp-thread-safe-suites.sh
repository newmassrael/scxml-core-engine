#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: cpp-thread-safe-suites.yml
#
# The suites that run the engine across threads, built thread-safe
# (SCE_THREAD_SAFE) and run under ThreadSanitizer: the C++ W3C programs and the
# interactive suite (the ctest label `w3c_cpp`), the integration cases of the
# BasicHTTP processor, and what a host reads of an Interpreter's run while the
# scheduler's thread drives it.
#
# WHY THESE. ThreadSanitizer ran none of them in any lane. Each of the
# BasicHTTP cases (an in-process listener on a thread of its own, posting into
# the engine's queue) skipped itself in every ThreadSanitizer build, on a crash
# glibc's getaddrinfo once had in a container whose nscd answered it (glibc
# bz 16743), which no report of a race ever supported; the skips are gone, and
# this is the run that says whether a race was behind them. The first case it
# ran crashed with no report: cpp-httplib looked the host's name up on a thread
# glibc starts for itself, which ThreadSanitizer cannot follow
# (HTTPLIB_USE_NON_BLOCKING_GETADDRINFO in the root CMakeLists.txt). The W3C
# programs and the interactive suite are the engine's whole conformance surface
# with a scheduler thread, a BasicHTTP listener and the queue they post into;
# the integration cases are the processor's own:
#   EventSchedulingTest.W3C_Test513_*, EventSchedulingTest.W3CHttpTestServer_*,
#   HttpEventTargetTest.* and SCXMLEventTest.SendActionExternalTarget*
# and ARunIsReadWhileAnotherThreadDrivesIt.*, whose race a W3C program reached in
# about every third run of this gate and those cases reach in every one.
#
# WHY A TREE OF ITS OWN, and not `cpp-thread-safe`'s: the same configuration
# (`sce_gate_thread_safe_tree` in lib.sh says why), with the test families
# `w3c` and `integration`, whose configure plans every W3C generation and
# every integration fixture. Shared, either gate would configure the tree again
# after the other, and the queue's ten cases would pay for this configure on
# every run. Only what the selected tests run is built: the label's programs,
# planned from the configured tree as one shard (scripts/lib/ctest_shards.py),
# and `integration_tests`; never the whole tree.
#
# WHY ITS OWN LANE: from cold that is the C++ W3C lane's build (which that lane
# spreads over six jobs) compiled with ThreadSanitizer, and every test run
# under it, so cpp-thread-safe-suites.yml runs it when what it builds or runs
# changes, and on a schedule: ThreadSanitizer reports only the races a run
# reached, so a run of an unchanged tree is one more draw of the interleavings.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# The tree .gitignore names for this configuration.
BUILD_DIR="build_thread_safe_suites"
FAMILIES="w3c;integration"
SCRATCH="$(mktemp -d)"
sce_gate_on_exit "rm -rf '$SCRATCH'"

sce_gate_thread_safe_tree "$BUILD_DIR" "$FAMILIES"

# A killed run leaves its log temporary behind forever; the gate that creates
# them is the one that clears them.
sce_prune_ctest_temporaries "$BUILD_DIR"

# glibc's name service cache answered getaddrinfo with a crash under
# ThreadSanitizer (glibc bz 16743, google/sanitizers#1409), in the container
# these cases once ran in. Where it runs, such a crash is the machine's, and
# the log says so before the cases run.
if [[ -S /var/run/nscd/socket ]]; then
    sce_gate_step "WARNING: nscd answers name lookups on this machine; a crash in getaddrinfo below is glibc bz 16743, not a race of the engine"
fi

# ── The integration cases ───────────────────────────────────────────────
INTEGRATION_FILTER="ARunIsReadWhileAnotherThreadDrivesIt.*:EventSchedulingTest.W3C_Test513_*:EventSchedulingTest.W3CHttpTestServer_*:HttpEventTargetTest.*:SCXMLEventTest.SendActionExternalTarget*"
sce_gate_step "building integration_tests"
sce_gate_build "$BUILD_DIR" --target integration_tests \
    || sce_gate_fail "integration_tests build"
PROGRAM="$BUILD_DIR/tests/integration_tests"
[[ -x "$PROGRAM" ]] \
    || sce_gate_fail "the build left no program at $PROGRAM"

# The program is ThreadSanitizer's, and how this machine starts one
# (`sce_gate_tsan_start` in lib.sh): the answer holds for every program of
# the tree, the W3C programs below included, and the gate ends with 3 where
# this machine starts no ThreadSanitizer program at all. So it is asked before
# the two parts.
sce_gate_tsan_start "$PROGRAM" "$SCRATCH/list.txt" --gtest_filter="$INTEGRATION_FILTER"

part_integration() {
    # Sixteen cases are what the filter selected when it was written (three of
    # ARunIsReadWhileAnotherThreadDrivesIt, two of EventSchedulingTest, nine of
    # HttpEventTargetTest, two of SCXMLEventTest); a shorter list is a case renamed
    # out of the filter.
    listed="$(grep -c '^  [A-Za-z_]' "$SCRATCH/list.txt" || true)"
    (( ${listed:-0} >= 16 )) \
        || sce_gate_fail "$PROGRAM lists ${listed:-0} case(s) for $INTEGRATION_FILTER, where sixteen were written"

    sce_gate_step "running $listed integration case(s) under ThreadSanitizer"
    LOG="$SCRATCH/integration.log"
    # Through ctest, with the registered command, environment and timeout of
    # IntegrationTests, narrowed to the cases by GoogleTest's own variable. The
    # setup of the fixture `sce_built` builds every target of the tree (the
    # staleness guard of tests/CMakeLists.txt); the build above made the one
    # program run here current, so the setup is excluded, as `cpp-thread-safe`
    # excludes it. `--verbose` keeps the program's report in the log, which the
    # count below reads.
    ctest_status=0
    sce_gate_tested --log "$LOG" -- ${SCE_GATE_RUN_UNDER[@]+"${SCE_GATE_RUN_UNDER[@]}"} \
          env GTEST_FILTER="$INTEGRATION_FILTER" \
          ctest --test-dir "$BUILD_DIR" -R '^IntegrationTests$' \
          --fixture-exclude-setup '^sce_built$' \
          --verbose --no-tests=error || ctest_status=$?
    (( ctest_status == 0 )) \
        || sce_gate_fail "an integration case failed, or ThreadSanitizer reported a race (above)"

    # Every case the program listed passed: a case GoogleTest skipped ends the
    # program with zero too, and the count of passed cases tells the two apart.
    passed="$(sed -n 's/.*\[  PASSED  \] \([0-9][0-9]*\) tests\{0,1\}\..*/\1/p' "$LOG")"
    passed="${passed##*$'\n'}"
    (( ${passed:-0} == listed )) \
        || sce_gate_fail "IntegrationTests passed ${passed:-0} of the $listed case(s) the filter selects; the rest were skipped or not run"
    sce_gate_step "$passed integration case(s) passed under ThreadSanitizer"
}

# ── The C++ W3C programs and the interactive suite ──────────────────────
part_w3c() {
    # Counted before anything of them is built, as `w3c-cpp` counts them: 200 test
    # numbers and the interactive suite today.
    registered="$(ctest --test-dir "$BUILD_DIR" -N -L w3c_cpp | grep -cE '^ *Test +#' || true)"
    sce_gate_step "registered w3c_cpp tests: $registered"
    (( registered >= 200 )) \
        || sce_gate_fail "only $registered w3c_cpp test(s) registered (expected at least 200); the run would claim more than it holds"

    # The label planned as one shard: the outputs its tests run, read from the
    # configured tree, and the whole-tree build fixture left out, so the build is
    # the label's and no more. A plan of one shard is the whole label, which
    # `sce_gate_w3c_cpp_suite` holds to every fixture of the registry.
    PLAN="$BUILD_DIR/ctest-plan-w3c-cpp"
    rm -rf "$PLAN"
    plan_status=0
    python3 scripts/lib/ctest_shards.py plan --build "$BUILD_DIR" --label w3c_cpp \
        --expect "$registered" --out "$PLAN" 1/1 || plan_status=$?
    case "$plan_status" in
        0) ;;
        3) sce_gate_cannot_run "scripts/lib/ctest_shards.py could not plan the w3c_cpp label on this machine (above)" ;;
        *) sce_gate_fail "scripts/lib/ctest_shards.py refused to plan the w3c_cpp label of $BUILD_DIR (above)" ;;
    esac

    # Run under SCE_GATE_RUN_UNDER, which `sce_gate_tsan_start` set above.
    sce_gate_w3c_cpp_suite "$BUILD_DIR" "$PLAN" "$SCRATCH/w3c" \
        "the thread-safe tree under ThreadSanitizer"
    sce_gate_step "$SCE_GATE_W3C_CASES W3C case(s) passed under ThreadSanitizer, $SCE_GATE_W3C_SKIPPED skipped, no race reported"
}

sce_gate_parts integration w3c
