#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: cpp-rule-set.yml
#
# Generated C++ and every header of SCE it includes hold the C++ rule set
# (docs/adr/0236, D6 and its amendment of 2026-12-26).
#
# The corpus is what the C++ lane replays: the machines of
# sce-build/tests/fixtures/static_datamodel, each with its saved unit, and the
# forge units they import. The lane's own configure generates it, scoped to that
# family of tests, so the corpus is no list of this gate's. Over it:
#
#   1. The generation rules run and nothing else, as cpp-interface-standard runs
#      them: the build graph names what they write, and that is the corpus.
#   2. tools/cpp-rule-set/corpus.py `read` compiles each generated file, and each
#      header of SCE one of them includes, alone, on GCC 8.3, GCC 9 and clang 19
#      with libc++, and reads them with clang-tidy and clang-query, each from a copy
#      whose line directives are empty lines, so that what an action holds is told by
#      the generated file and not by its document. The class table
#      (tools/cpp-rule-set/rule_set_classes.py) says which warning, check or query
#      finds which class.
#   3. The scenario suite is built with a global `operator new` that counts
#      (SCE_COUNT_ALLOCATIONS) and replays every scenario, and writes how many
#      allocations each step of each machine made.
#   4. `judge` holds both to tools/cpp-rule-set/baseline.tsv, the findings still
#      owed, both ways: one it does not list fails, and so does a line of it that
#      nothing finds.
#
# What was found and what was counted stay in build_rule_set/cpp-rule-set/, and
# beside them baseline.tsv, the baseline the run makes, whatever its verdict: a
# baseline is written by a run and never by hand. Until the first is committed
# this gate fails and says that nothing was compared, since it runs for the first
# time once it has landed.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

READER=tools/cpp-rule-set/corpus.py
IMAGE="the image of the rule set carries it (tools/ci-images/cpp-rule-set/Containerfile)"

[[ -n "${GCC_8_ROOT:-}" && -x "${GCC_8_ROOT}/bin/g++" ]] \
    || sce_gate_cannot_run "GCC 8.3 is not under GCC_8_ROOT ('${GCC_8_ROOT:-}'); $IMAGE"
for tool in g++-9 clang++-19 clang-query-19 clang-tidy-19 cmake ninja; do
    command -v "$tool" >/dev/null 2>&1 \
        || sce_gate_cannot_run "$tool is not on PATH; $IMAGE"
done

sce_gate_step "the reader's own cases"
python3 -m unittest discover -s tools/cpp-rule-set/tests -q \
    || sce_gate_fail "the rule set's tool failed its own cases, so its verdict cannot be read"

CODEGEN="$(sce_gate_codegen)" \
    || sce_gate_fail "could not provide sce-codegen, which generates the corpus"

# A tree of its own, since the count replaces the suite's global operators, kept
# between runs as a cache (lib.sh, "A gate's build tree is a build cache"). What
# a run read and counted is the run's alone.
BUILD_DIR="build_rule_set"
RUN_DIR="$BUILD_DIR/cpp-rule-set"

sce_gate_step "configuring the C++ lane's machines"
sce_gate_configure_tree "$SCE_REPO_ROOT" "$BUILD_DIR" \
      -DCMAKE_BUILD_TYPE=Debug \
      -DSCE_TEST_FAMILIES=static_datamodel \
      -DSCE_COUNT_ALLOCATIONS=ON \
      -DBUILD_EXAMPLES=OFF \
      -DSCE_CODEGEN="$CODEGEN" \
    || { tail -40 "$BUILD_DIR/sce_gate_configure.log" >&2; sce_gate_fail "configure"; }
rm -rf "$RUN_DIR"
mkdir -p "$RUN_DIR"

sce_gate_step "generating the corpus"
ninja -C "$BUILD_DIR" -t targets all >"$RUN_DIR/targets.txt" \
    || sce_gate_fail "could not read the build graph"
python3 tools/interface-standard/interface_standard.py generation-outputs \
        --ninja-targets "$RUN_DIR/targets.txt" --build-dir "$BUILD_DIR" \
        --out "$RUN_DIR/outputs.txt" \
    || sce_gate_fail "could not list the generated headers in the build graph"
mapfile -t OUTPUTS <"$RUN_DIR/outputs.txt"
sce_gate_build "$BUILD_DIR" --target "${OUTPUTS[@]}" \
    || sce_gate_fail "generation (${#OUTPUTS[@]} output(s))"

sce_gate_step "reading the corpus on the three toolchains"
python3 "$READER" read --build-dir "$BUILD_DIR" --outputs "$RUN_DIR/outputs.txt" \
        --work "$RUN_DIR/units" --out "$RUN_DIR/found.json" \
        --clang "clang++-19 -stdlib=libc++" \
        --compiler "${GCC_8_ROOT}/bin/g++" --compiler g++-9 \
        --jobs "$(sce_build_jobs)" \
    || sce_gate_fail "the corpus could not be read"

sce_gate_step "building the scenario suite that counts allocations"
sce_gate_build "$BUILD_DIR" --target static_datamodel_generated_cpp_test \
    || sce_gate_fail "static_datamodel_generated_cpp_test build"

# The suite's scenarios and no other test of the program, each replayed once.
# `--fixture-exclude-setup sce_built`: the fixture builds the whole tree, and the
# one program run was built just above (ecma262-lowered-cpp.sh says what it cost).
sce_gate_step "replaying every scenario and counting its allocations"
sce_gate_tested -- env GTEST_FILTER='StaticScenario/*' \
      SCE_ALLOCATION_REPORT="$SCE_REPO_ROOT/$RUN_DIR/allocations.tsv" \
      ctest --test-dir "$BUILD_DIR" -R '^static_datamodel_generated_cpp$' \
      --fixture-exclude-setup '^sce_built$' --output-on-failure --no-tests=error \
    || sce_gate_fail "a scenario does not replay in the build that counts allocations"

sce_gate_step "holding what was found to the baseline"
python3 "$READER" judge --found "$RUN_DIR/found.json" \
        --allocations "$RUN_DIR/allocations.tsv" --made "$RUN_DIR/baseline.tsv" \
    || sce_gate_fail "generated C++ or a header it includes breaks the rule set; the lines above name the file, the line and the class"
