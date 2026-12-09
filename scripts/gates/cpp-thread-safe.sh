#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: cpp-suite.yml
#
# The C++ event queue built thread-safe (SCE_THREAD_SAFE) and run under
# ThreadSanitizer.
#
# `EventQueueManager` (sce/include/core/EventQueueManager.h) takes its lock only
# where SCE_THREAD_SAFE is defined, and the option that defines it, PUBLIC on
# sce_base, is OFF in every tree the other gates configure. So the four cases
# that race the queue from many threads were compiled by no build and run by
# none: their file held them behind an `#ifdef` and compiled, in their place, a
# case that skipped, which every run of the C++ suite counted. This gate
# configures the option and runs them, with the cases of `processAll` whose
# handler uses the queue it drains, which with the lock waited on themselves
# while the drain kept it through the handler.
#
# WHY A TREE OF ITS OWN: the option and ThreadSanitizer are settings of the
# whole tree (`sce_gate_thread_safe_tree` in lib.sh says why, and why it is
# not the tree of `cpp-thread-safe-suites`). This one registers the one test
# family that holds the cases (SCE_TEST_FAMILIES=thread_safe,
# cmake/SCETestFamilies.cmake) and the gate builds the one program, so no
# other suite is configured, planned or built here.
#
# WHY UNDER ThreadSanitizer: the cases count what they raise and pop, which
# finds an event lost or doubled when two threads happen to collide in the
# queue. A method that reads the queue without its lock loses nothing a count
# can see; ThreadSanitizer reports the unordered access whenever two threads
# reach it, whatever the timing.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# The tree .gitignore names for this configuration.
BUILD_DIR="build_thread_safe"
TARGET="event_queue_thread_safety_tests"
CASE="EventQueueManagerThreadSafetyTests"
SCRATCH="$(mktemp -d)"
sce_gate_on_exit "rm -rf '$SCRATCH'"

sce_gate_thread_safe_tree "$BUILD_DIR" thread_safe

sce_gate_step "building $TARGET"
sce_gate_build "$BUILD_DIR" --target "$TARGET" \
    || sce_gate_fail "$TARGET build"
PROGRAM="$BUILD_DIR/tests/$TARGET"
[[ -x "$PROGRAM" ]] \
    || sce_gate_fail "the build left no program at $PROGRAM"

# The program is ThreadSanitizer's, and how this machine starts it
# (`sce_gate_tsan_start` in lib.sh): its list of cases is asked for, with
# address randomisation off where the runtime needs that, and the gate ends
# with 3 where this machine starts no ThreadSanitizer program at all.
sce_gate_tsan_start "$PROGRAM" "$SCRATCH/list.txt"

# The cases the program holds, each a line its list indents under its suite.
# Ten are what its two files were written with (five each); a list shorter than
# that is a file that lost cases, and the run below would hold the program only
# to itself.
listed="$(grep -c '^  [A-Za-z_]' "$SCRATCH/list.txt" || true)"
(( ${listed:-0} >= 10 )) \
    || sce_gate_fail "$PROGRAM lists ${listed:-0} case(s); tests/concurrency/EventQueueManagerThreadSafetyTest.cpp and EventQueueManagerProcessAllTest.cpp hold ten"

sce_gate_step "running $CASE: $listed case(s) under ThreadSanitizer"
LOG="$SCRATCH/ctest.log"
# Through ctest, with the case's registered command and timeout. The setup of
# the fixture `sce_built`, which every test of tests/CMakeLists.txt requires,
# builds every target of the tree (the staleness guard there); the build above
# made the one program run here current, so the setup is excluded, as
# `ecma262-lowered-cpp` excludes it. `--verbose` keeps the program's own
# report in the log, which the count below reads.
ctest_status=0
sce_gate_tested --log "$LOG" -- ${SCE_GATE_RUN_UNDER[@]+"${SCE_GATE_RUN_UNDER[@]}"} ctest --test-dir "$BUILD_DIR" -R "^${CASE}\$" \
      --fixture-exclude-setup '^sce_built$' \
      --verbose --no-tests=error || ctest_status=$?
(( ctest_status == 0 )) \
    || sce_gate_fail "the event queue's thread-safety cases failed, or ThreadSanitizer reported a race (above)"

# Every case the program listed passed. ctest's status says the program ended
# with zero, and a case GoogleTest skipped ends it with zero too: the count of
# passed cases is what tells the two apart.
passed="$(sed -n 's/.*\[  PASSED  \] \([0-9][0-9]*\) tests\{0,1\}\..*/\1/p' "$LOG")"
passed="${passed##*$'\n'}"
(( ${passed:-0} == listed )) \
    || sce_gate_fail "$CASE passed ${passed:-0} of the $listed case(s) its program lists; the rest were skipped or not run"
sce_gate_step "$passed case(s) of the thread-safe event queue passed under ThreadSanitizer, no race reported"
