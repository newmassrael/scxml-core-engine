#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: install-consumer.yml
#
# An installed SCE builds what its own generator writes, and so does an SCE a
# project builds as a subproject.
#
# The install exports `sce-codegen`, its templates and `SCECodegen.cmake`, so a
# consumer of an installed tree generates C++ with it, and that C++ includes the
# Forge C++ runtime (`sce/forge/algorithm.h`, `optional.h`, `span.h`). Until
# that runtime was an exported target of the main project, the install shipped
# one of its headers and only under SCE_ENABLE_MESH, no target carried its
# include directory, and the test that would have said so was opt-in and run by
# no lane: an installed SCE could not compile the C++ it generated, and nothing
# reported it.
#
# The measurement, and why it has this shape:
#
#   1. A scratch configure of the main project with tests and examples off and
#      the mesh at its default (off), because generated statechart code needs
#      the Forge runtime without the mesh, and a configure that turned the mesh
#      on would hide a rule that installs the runtime only for it. Its own
#      directory, because the install is of a built tree and a developer's
#      `build/` is theirs.
#   2. The build: `cmake --install` installs built artifacts, so every
#      installable target is built first.
#   3. `tests/install_tree_consumer/run.sh` against that tree: install to a
#      scratch prefix, then seven probe projects that find the package there.
#      Three include each tier's headers; the fourth generates a statechart
#      with the INSTALLED SCECodegen.cmake and sce-codegen, links SCE::sce_base
#      alone, compiles at C++17 with warnings as errors, and runs; the fifth
#      does the same for a standard algorithm and the one it imports, through
#      `sce_add_forge` (docs/adr/0111, D6); the sixth is a C project that
#      finds the C runtimes alone, generates the C11 headers of the seams of
#      `tests/seam_consumer` through `sce_add_forge` with their limits
#      moved, one of them of a byte string that includes the C forge runtime,
#      compiles the seams' bodies and worlds against them with warnings as
#      errors, and runs them; the seventh is a C++ target that links the C++
#      tier and the C forge runtime and includes headers of both, the C
#      runtime's `sce/c/forge/*.h` beside the C++ runtime's `sce/forge/*.h`.
#   4. `tests/subproject_consumer/run.sh`: a project that adds the checkout
#      with add_subdirectory (README.md, "Method 2"), configured with the
#      options of a project that reported it could not: SCE's CMake named its
#      own tree by the top of the build, which is that project's. It links the
#      reference host's COSE operations, the Forge C++ runtime and sce_base,
#      generates a machine in its own directory, and runs; its configure
#      refuses SCE's development targets and SCE's own build options in it.
#   5. `tests/codegen_build_consumer/run.sh`: a crate of its own workspace,
#      as another repository's is, whose build script generates through
#      `sce-codegen-build` with the generator built here, and whose tests call
#      what it generated and run the rows its documents state, under
#      `-D warnings` with no feature of its own (docs/adr/0111, D6).
#   6. `tests/seam_consumer/run.sh`: a crate of its own workspace whose build
#      script generates a statechart and the seam it imports through
#      `sce-codegen-build`, with a limit moved, and whose tests run the
#      machine through the seam's checked caller of the body the crate gives
#      (docs/SCE_SEAMS.md, section 4.3).
#
# The generator formats the C++ it writes with clang-format of major 19 and
# refuses without it (docs/SCE_CODEGEN_DETERMINISM.md section 9); the installed
# generator in the fourth probe does the same, so the workflow installs it.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

CODEGEN="$(sce_gate_codegen)" \
    || sce_gate_fail "could not provide sce-codegen, which the configure needs and the install ships"

WORK="$(mktemp -d)"
sce_gate_on_exit "rm -rf '$WORK'"

part_installed_tree() {
    # The root CMakeLists refuses a binary directory not named `build` or `build_*`.
    BUILD_DIR="$WORK/build_install_consumer"

    GENERATOR=()
    command -v ninja >/dev/null 2>&1 && GENERATOR=(-G Ninja)

    sce_gate_step "configuring $BUILD_DIR (no tests, no examples, mesh at its default)"
    if ! cmake -S . -B "$BUILD_DIR" ${GENERATOR+"${GENERATOR[@]}"} \
            -DCMAKE_BUILD_TYPE=Release \
            -DBUILD_TESTS=OFF -DBUILD_EXAMPLES=OFF \
            -DSCE_CODEGEN="$CODEGEN" \
            -Wno-dev >"$WORK/configure.log" 2>&1; then
        tail -60 "$WORK/configure.log" >&2
        sce_gate_fail "configure"
    fi

    sce_gate_step "building what the install ships"
    sce_gate_build "$BUILD_DIR" \
        || sce_gate_fail "build of the installable targets"

    sce_gate_step "installing to a scratch prefix and building the consumer probes against it"
    bash tests/install_tree_consumer/run.sh "$SCE_REPO_ROOT" "$BUILD_DIR" \
        || sce_gate_fail "an installed SCE does not serve its consumer (the failing probe and its output are above)"
}

part_subproject() {
    sce_gate_step "configuring, building and running a project that adds SCE with add_subdirectory"
    bash tests/subproject_consumer/run.sh "$SCE_REPO_ROOT" "$CODEGEN" \
        || sce_gate_fail "SCE does not serve a project that builds it as a subproject (the failing step and its output are above)"
}

part_codegen_build() {
    sce_gate_step "building and testing a crate whose build script generates through sce-codegen-build"
    bash tests/codegen_build_consumer/run.sh "$CODEGEN" "$WORK/codegen_build_consumer" \
        || sce_gate_fail "a crate's build script does not generate through sce-codegen-build (the failing step and its output are above)"
}

part_seam() {
    sce_gate_step "building and testing a crate whose statechart calls a seam of its own through sce-codegen-build"
    bash tests/seam_consumer/run.sh "$CODEGEN" "$WORK/seam_consumer" \
        || sce_gate_fail "a crate's statechart does not run through the seam it generates (the failing step and its output are above)"
}

sce_gate_parts installed_tree subproject codegen_build seam
