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
# WHY A TREE OF ITS OWN: the definition is PUBLIC on sce_base, so the option is
# a property of the whole tree, as SCE_SCRIPT_ENGINE is for
# `ecma262-lowered-cpp`; and ThreadSanitizer is a setting of the whole program
# (ENABLE_TSAN in the root CMakeLists.txt, which acts on a Debug tree only). The
# tree registers the one test family that holds the cases
# (SCE_TEST_FAMILIES=thread_safe, cmake/SCETestFamilies.cmake) and the gate
# builds the one program, so no other suite is configured, planned or built
# here. It is kept between runs as a build cache, as `build_lua` is.
#
# WHY UNDER ThreadSanitizer: the cases count what they raise and pop, which
# finds an event lost or doubled when two threads happen to collide in the
# queue. A method that reads the queue without its lock loses nothing a count
# can see; ThreadSanitizer reports the unordered access whenever two threads
# reach it, whatever the timing.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# The root configure resolves the generator (cmake/SCEFindCodegen.cmake), so it
# is resolved the way every other in-tree consumer resolves it.
CODEGEN="$(sce_gate_codegen)" \
    || sce_gate_fail "could not provide sce-codegen, which the configure of the main project needs"

# The tree .gitignore names for this configuration (the root CMakeLists refuses
# a build directory whose leaf is not `build` or `build_*`).
BUILD_DIR="build_thread_safe"
TARGET="event_queue_thread_safety_tests"
CASE="EventQueueManagerThreadSafetyTests"
SCRATCH="$(mktemp -d)"
sce_gate_on_exit "rm -rf '$SCRATCH'"

sce_gate_step "configuring $BUILD_DIR: SCE_THREAD_SAFE=ON, ThreadSanitizer, the thread_safe family"
sce_gate_configure_tree "$SCE_REPO_ROOT" "$BUILD_DIR" \
      -DCMAKE_BUILD_TYPE=Debug \
      -DENABLE_TSAN=ON \
      -DSCE_THREAD_SAFE=ON \
      -DSCE_TEST_FAMILIES=thread_safe \
      -DBUILD_EXAMPLES=OFF \
      -DSCE_CODEGEN="$CODEGEN" \
    || { tail -40 "$BUILD_DIR/sce_gate_configure.log" >&2; sce_gate_fail "SCE_THREAD_SAFE=ON configure"; }

# What the configure decided, read back from the cache rather than assumed from
# the arguments: a kept tree, or a cache restored by CI, could hold other
# values, and the gate would then describe a tree that does not exist.
cached() {
    sed -n "s/^$1:[A-Z]*=//p" "$BUILD_DIR/CMakeCache.txt"
}
[[ "$(cached SCE_THREAD_SAFE)" == ON ]] \
    || sce_gate_fail "$BUILD_DIR is configured with SCE_THREAD_SAFE='$(cached SCE_THREAD_SAFE)', not ON: the queue would be built without its lock"
[[ "$(cached ENABLE_TSAN)" == ON && "$(cached CMAKE_BUILD_TYPE)" == Debug ]] \
    || sce_gate_fail "$BUILD_DIR is configured with ENABLE_TSAN='$(cached ENABLE_TSAN)' and CMAKE_BUILD_TYPE='$(cached CMAKE_BUILD_TYPE)'; ThreadSanitizer is built only with ENABLE_TSAN=ON in a Debug tree"

sce_gate_step "building $TARGET"
sce_gate_build "$BUILD_DIR" --target "$TARGET" \
    || sce_gate_fail "$TARGET build"
PROGRAM="$BUILD_DIR/tests/$TARGET"
[[ -x "$PROGRAM" ]] \
    || sce_gate_fail "the build left no program at $PROGRAM"

# The program is ThreadSanitizer's, or the run below would judge a program
# that reports no race at all. An instrumented module calls the runtime's
# initialiser from its constructor, under GCC and Clang alike. The symbols are
# read whole before they are searched: `nm | grep -q` is a race under
# pipefail, `grep` closing the pipe while `nm` still writes.
symbols="$(nm "$PROGRAM")" \
    || sce_gate_fail "could not read the symbols of $PROGRAM"
grep -q '__tsan_init' <<<"$symbols" \
    || sce_gate_fail "$PROGRAM is not compiled with ThreadSanitizer (no __tsan_init): the -fsanitize=thread of ENABLE_TSAN did not reach it"

# halt_on_error: the first race ends the program, non-zero, with its report.
# ignore_noninstrumented_modules: the system's libraries are not built with
# ThreadSanitizer, and their accesses are not the queue's.
export TSAN_OPTIONS="halt_on_error=1:second_deadlock_stack=1:ignore_noninstrumented_modules=1"

# WHETHER ThreadSanitizer CAN START HERE. Its runtime keeps its shadow memory at
# fixed addresses and refuses to start when the kernel has placed a mapping
# where it does not expect one ("unexpected memory mapping"; a newer runtime
# says its "memory layout is incompatible" and tries to turn the randomisation
# off itself), which a kernel randomising mmap with more bits than the runtime
# knows does: measured
# 2026-09-25 on the build machine (scripts/build_tsan.sh), every program died
# so before its first test and ran to completion under `setarch -R`. So the
# program is asked for its list of cases first, and when the runtime refuses,
# asked again with address randomisation off. A sandbox that refuses that too
# (Docker's default seccomp profile refuses the personality it asks for) is a
# fact about the machine, not about the tree.
RUN=()
list_cases() {
    ${RUN[@]+"${RUN[@]}"} "$PROGRAM" --gtest_list_tests >"$SCRATCH/list.txt" 2>&1
}
if ! list_cases; then
    grep -qE 'unexpected memory mapping|memory layout is incompatible' "$SCRATCH/list.txt" || {
        cat "$SCRATCH/list.txt" >&2
        sce_gate_fail "$PROGRAM did not list its cases"
    }
    RUN=(setarch "$(uname -m)" -R)
    if ! "${RUN[@]}" true 2>"$SCRATCH/setarch.txt"; then
        cat "$SCRATCH/list.txt" "$SCRATCH/setarch.txt" >&2
        sce_gate_cannot_run "ThreadSanitizer's runtime refused this kernel's address layout, and this machine will not turn address randomisation off for it (setarch -R, above). Nothing is claimed about the tree; run the gate where vm.mmap_rnd_bits is at most 28, or where setarch -R is allowed."
    fi
    list_cases || {
        cat "$SCRATCH/list.txt" >&2
        sce_gate_fail "$PROGRAM did not list its cases with address randomisation off either"
    }
    sce_gate_step "ThreadSanitizer starts here only with address randomisation off; the cases run under setarch -R"
fi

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
sce_gate_tested --log "$LOG" -- ${RUN[@]+"${RUN[@]}"} ctest --test-dir "$BUILD_DIR" -R "^${CASE}\$" \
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
