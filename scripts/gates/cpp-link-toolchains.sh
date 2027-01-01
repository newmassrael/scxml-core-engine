#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: cpp-link-toolchains.yml
#
# docs/adr/0233, D3: a generated C++ machine that imports a link compiles at
# C++17 with every warning an error, links with the engine's compiled base
# built by the same compiler, and runs to the result the C11 lane's test of the
# same document holds it to, on each of the three toolchains a consumer builds
# it with: GCC 8.3 (a real-time system's), GCC 9 (a host's) and clang with
# libc++.
#
# Two tests are that measurement, sce-build's
# `a_cpp_machine_runs_its_links_as_the_c11_machine_does` and, for the replay
# library a consumer includes (docs/adr/0254),
# `a_cpp_machine_replays_its_scenarios`. Each finds its C++
# compiler by `SCE_TOOL_GXX`, the C compiler of the hosted atomics and of the
# C11 link headers by `SCE_TOOL_GCC`, and reads its C++ flags from
# `SCE_CXXFLAGS`, which it takes as C++17 with -Wall -Wextra -Wpedantic
# -Werror where that is empty. This gate builds each test once and runs it once
# per toolchain, each named by those three variables. The toolchains are the
# host image's (tools/ci-images/host/Containerfile): GCC 8.3 under GCC_8_ROOT,
# g++-9, and clang-19 with libc++-19. Each is a part of the gate
# (`sce_gate_part`), so the lane hears of every one that fails.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# A compiler the test does not find is a failure here, never a skip.
export SCE_REQUIRE_TOOLS=1

TESTS=(--test a_cpp_machine_runs_its_links_as_the_c11_machine_does
       --test a_cpp_machine_replays_its_scenarios)

[[ -n "${GCC_8_ROOT:-}" && -x "${GCC_8_ROOT}/bin/g++" && -x "${GCC_8_ROOT}/bin/gcc" ]] \
    || sce_gate_cannot_run "GCC 8.3 is not under GCC_8_ROOT ('${GCC_8_ROOT:-}'): the host image carries it (tools/ci-images/host/Containerfile, the stage gcc-8)"
for tool in g++-9 gcc-9 clang++-19 clang-19; do
    command -v "$tool" >/dev/null 2>&1 \
        || sce_gate_cannot_run "$tool is not on PATH: the host image carries it (tools/ci-images/host/Containerfile)"
done

sce_gate_step "building the tests"
sce_gate_tested -- cargo test -p sce-build --features cli "${TESTS[@]}" --no-run \
    || sce_gate_fail "building the tests"

# toolchain <label> <C++ compiler> <C compiler> <C++ flags, empty for the test's own>
toolchain() {
    local label="$1" cxx="$2" cc="$3" flags="$4"
    sce_gate_step "$label: $("$cxx" --version | sed -n 1p)"
    sce_gate_tested -- env SCE_TOOL_GXX="$cxx" SCE_TOOL_GCC="$cc" SCE_CXXFLAGS="$flags" \
        cargo test -p sce-build --features cli --no-fail-fast "${TESTS[@]}" \
        || sce_gate_fail "a generated C++ machine does not hold on $label"
}

sce_gate_part gcc_8 \
    toolchain "GCC 8.3" "${GCC_8_ROOT}/bin/g++" "${GCC_8_ROOT}/bin/gcc" ""
sce_gate_part gcc_9 \
    toolchain "GCC 9" "$(command -v g++-9)" "$(command -v gcc-9)" ""
sce_gate_part clang_19_libcxx \
    toolchain "clang 19 with libc++" "$(command -v clang++-19)" "$(command -v clang-19)" \
    "-std=c++17 -stdlib=libc++ -Wall -Wextra -Wpedantic -Werror"
