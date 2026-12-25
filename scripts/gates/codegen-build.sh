#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: none
#
# Build the generator every downstream gate executes.
#
# A prerequisite rather than a gate in its own right: `nostd-mcu`,
# `forge-go`, `forge-cpp` and `example-codegen` all run
# `target/debug/sce-codegen`, and declare it through `deps` in the registry
# so selecting any of them pulls this in.
#
# Debug profile. The generator's cost is process start-up and I/O, not
# optimisation — measured at 2.75s vs 2.89s over forty runs of the largest
# fixture, with the two profiles producing byte-identical output across all
# 1588 committed generated files. Building it in release compiled the entire
# dependency tree a second time, sharing nothing with the clippy or workspace
# test runs: 145.7s against 24.6s in a tree those gates had already warmed.
# `cargo test --release` in `forge-rust` is a different thing and stays —
# that one pins optimised floating-point output, which is what ships.
#
# A unit of a plan that was GIVEN the generator builds none. The action
# `sce-codegen` of bx.toml built it once for every run of a landing
# (scripts/build_codegen_product.sh, which looks for the paths below in what it
# hands out), and a gate that depends on this one finds it where the locator
# looks first. Here it answers that it was built from this tree. One that does
# not is no verdict about the tree and no reason to build another: the unit was
# placed for the memory of a run that compiles nothing.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

if sce_gate_uses sce-codegen; then
    source "$SCE_REPO_ROOT/scripts/lib/sce_codegen.sh"
    sce_codegen_given "$SCE_REPO_ROOT" >/dev/null \
        || sce_gate_cannot_run "this unit was to be given $SCE_CODEGEN_PRODUCT, and there is none there that was built from this tree and runs here"
    sce_gate_judged "the generator this unit was given ($SCE_CODEGEN_PRODUCT) was built from this tree, by the action sce-codegen of bx.toml"
fi

sce_gate_tested -- cargo build --bin sce-codegen --features cli -p sce-build \
    || sce_gate_fail "sce-codegen build"

# That the program names no path of this machine ("The generator names no
# machine" in lib.sh).
sce_gate_generator_names_no_machine
