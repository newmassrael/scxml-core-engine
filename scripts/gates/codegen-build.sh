#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: none
#
# Build the generator every downstream gate executes.
#
# A prerequisite rather than a gate in its own right: a gate that runs the
# generator names this one in the `deps` of its registry entry, so selecting it
# pulls this in. The entries are the list of them.
#
# In the `dev` profile, for the reason scripts/lib/sce_codegen.sh gives where
# it says which build it looks for first. Another gate's runs leave little of it
# done: a cargo test compiles the crates under the generator at another level,
# and clippy compiles none of them to code. The command took 4 min 48 s in a
# job of hosted run 51852823632 whose compile cache did not hold the generator,
# and 27 to 35 s in the three whose cache did.
# `cargo test --release` in `forge-rust` is a different thing: that one pins
# optimised floating-point output, which is what ships.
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
