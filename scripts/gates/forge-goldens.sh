#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: none
#
# The goldens of tests/forge/expected are what the generator writes: the
# test the bx action `regen-forge-goldens` runs with `UPDATE_GOLDEN` set
# (scripts/regen_all_committed_trees.sh, `step_forge_goldens`), run here
# without it, so that a golden the generator no longer writes fails the
# gate. The registry entry says why the landing queue judges it.
#
# In the profile `dev`, where the workspace's tests are in `test`: the whole
# test asks for less of the generator's time than optimising it takes
# (docs/adr/0196, the amendment on the profile of the goldens). The action's
# step names the same profile, and the registry's self-test holds the two
# together.
#
# The test builds what its cases compile against itself, the Kotlin forge
# runtime among it (`forge_runtime_jar` in sce-repository-tests/src/kotlin.rs).
# In a landing `sce_gate_run_suite` runs it under SCE_REQUIRE_TOOLS, so a case
# that finds a compiler missing ends the gate as could not run instead of
# passing (lib.sh, "A landing counts no skip as a pass").

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# `kotlinc` runs on the JVM `JAVA_HOME` names, as Gradle does, and writes for the
# target the runtimes' build declares.
sce_gate_require_jdk "$SCE_REPO_ROOT/backends/kotlin/forge-runtime/build.gradle.kts"

# One case compiles the chain sets under the nightly the gates pin as well, and
# finds it by its place (`pinned_nightly_bin` in the test).
source "$SCE_REPO_ROOT/scripts/lib/rust_toolchains.sh"
sce_gate_require_rust "$SCE_RUST_NIGHTLY"

sce_gate_run_suite "the forge conformance goldens" \
    cargo test --profile dev -p sce-build --features cli --test forge_conformance

# The program cargo built beside that test names no path of this machine either
# ("The generator names no machine" in lib.sh).
sce_gate_generator_names_no_machine
