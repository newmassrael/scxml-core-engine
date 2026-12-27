#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Configure the main CMake tree, for a caller that is about to run a ctest
# mutation round over it.
#
# `mutation-rounds` refuses (exit 3) when a selected casefile drives its round
# through ctest and `build/` is not configured: there is nothing to select from
# and nothing to rebuild, and reporting green over that would be the silent
# coverage loss the gate exists to remove. That refusal is the right answer for
# a developer — configuring and building this tree is half an hour, and a gate
# that started spending it on their behalf would be deciding something that is
# theirs to decide — which leaves the parties nobody iterates with needing a
# step that does it: CI, and the landing queue's judgment of an update to main,
# where the gate runs this script itself rather than refusing.
#
# The step lived in the lane's YAML and both halves of it were wrong. It
# configured without building `sce-codegen` first, which cannot work on a
# runner (`cmake/SCEFindCodegen.cmake` stops with a FATAL_ERROR), and it
# configured `CMAKE_BUILD_TYPE=Debug` against the `RelWithDebInfo` every gate
# requires — `sce_main_build_dir` refuses any other build type in as many
# words, so the lane would have spent that half-hour producing a tree the gate
# it serves then declined to judge. Neither was noticed because nothing had run
# it: the lane's ctest path was first reached on 2026-08-17, 34 commits after
# the casefiles that need it were written.
#
# So the recipe is here, once, and both callers reach it by name: the lane runs
# this script, and the gate's refusal message tells a developer to run the same
# one. A tree that CI builds and a tree a developer builds differing in build
# type is not a difference a suite can see — it is a difference in what the
# suite was measuring.
#
#     scripts/prepare_ctest_tree.sh
#
# Honours `SCE_W3C_BUILD_DIR` because `sce_main_build_dir` does; without it the
# tree is `build/`, which is the directory the casefiles' ctest selectors name.

source "$(dirname "${BASH_SOURCE[0]}")/gates/lib.sh"

# A round's compiles go through a launcher that shows a warning where the round
# asks for that and refuses it everywhere else, so the tree is the gates' own in
# every other respect. It stands in front of the compiler cache the tree would
# have had: the one this run was handed, or the ccache the root CMakeLists.txt
# takes where none was.
for lang in C CXX; do
    launcher="CMAKE_${lang}_COMPILER_LAUNCHER"
    cache="${!launcher:-$(command -v ccache || true)}"
    export "$launcher=$SCE_REPO_ROOT/scripts/lib/compile_showing_warnings.sh${cache:+;$cache}"
done

#
# Configured and not built. The round builds what its tests run and what those
# are built from (`mutation_ctest_closure_of_selection` in `scripts/mutate`),
# and a baseline that does not build stops the round with the build's own
# output, so nothing is left for a whole-tree build here to attribute. It used
# to build everything, because the round once discarded its build log; measured
# on run 39948952108 (2026-10-23), that build was 60 to 75 minutes of every
# C++ round job, spent mostly on targets the round never ran.
sce_main_build_dir

# CMake reads those variables where its cache holds no launcher yet. A tree
# configured before keeps the one it has, so it is told.
configured="$(sed -n 's/^CMAKE_CXX_COMPILER_LAUNCHER:[A-Z]*=//p' "$SCE_MAIN_BUILD_DIR/CMakeCache.txt")"
if [[ "$configured" != "$CMAKE_CXX_COMPILER_LAUNCHER" ]]; then
    sce_gate_step "configuring $SCE_MAIN_BUILD_DIR to compile through scripts/lib/compile_showing_warnings.sh"
    cmake -B "$SCE_MAIN_BUILD_DIR" -Wno-dev \
          -DCMAKE_C_COMPILER_LAUNCHER="$CMAKE_C_COMPILER_LAUNCHER" \
          -DCMAKE_CXX_COMPILER_LAUNCHER="$CMAKE_CXX_COMPILER_LAUNCHER" \
          >>"$SCE_MAIN_BUILD_DIR/sce_gate_configure.log" 2>&1 \
        || sce_gate_fail "configuring the compiler launcher (the whole output: $SCE_MAIN_BUILD_DIR/sce_gate_configure.log)"
fi
