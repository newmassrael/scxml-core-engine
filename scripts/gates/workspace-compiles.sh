#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: none
#
# Every target of every member of the workspace compiles. The registry entry
# says why the landing queue judges it, and docs/adr/0196 what it replaced: a
# compile each session ran on its own branch before it submitted.
#
# It is the compile alone. The lint of the same targets is the gate `clippy`,
# which hosted CI audits after landing, and both take their features from
# scripts/lib/workspace_features.sh, which says what each is for. A rustc
# warning fails it as it fails every build of a gate
# (scripts/lib/rust_warnings.sh, which lib.sh sources).
#
# THREE COMMANDS, SO THAT THE LARGEST COMPILES DO NOT STAND TOGETHER. A check of
# the workspace compiles the libraries of the generator, the core sce-gen-core
# and the printers sce-gen-emit the largest of them, in three forms: built, for
# the build scripts that link them, checked, and checked with their unit tests.
# While they were one library its peaks were 9,867, 4,775 and 6,404 MB, on
# 2026-12-26 (docs/adr/0196, the amendments of that day on this gate;
# docs/adr/0245). One command starts all three as soon as what they depend on is
# there, and needed up to 15,842 MB. So each has a command: the first builds the
# libraries, the second finds that done and checks what no test is part of, and
# the third finds both done and checks the tests.
#
# THE FIRST ASKS FOR ONE TEST, OF A CRATE WHOSE BUILD SCRIPT LINKS THE GENERATOR.
# Cargo builds the generator for that build script, and nothing the test is
# compiled with is a crate of the generator, so no check of it can start. The
# build is the one the other commands look for, for two reasons. Cargo resolves
# the features of the crates it is made of alike: from the same packages, all of
# them, from the same features, and with what the dev-dependencies ask for,
# which a test turns on. And the root manifest states the debug information of
# what a build script links, which cargo would otherwise decide by what else the
# command compiles: the second built the generator again until it did
# (docs/adr/0196, the amendment of 2026-12-26 on that table).
# `generator_build_beside_its_check` in tools/git-hooks/gate_registry.py holds
# the script to each of these, and its self-test runs at the commit. Any test of such a crate would do. This one's
# crate is the smallest of them: it depends on the runtime alone.
#
# The second asks for the examples as well, and not for their own sake: cargo
# turns on the features the dev-dependencies ask for only where a target that
# may use them is asked for. Without one, 17 packages resolve to other features
# than in the third command (cargo tree, 2026-12-26), crates the generator
# depends on among them, and would be compiled again there with all that depends
# on them.
#
# WHAT STILL STANDS TOGETHER. In the second command the check of the generator
# and that of sce-rust-tests, 9,626 MB together. In the third the checks with
# their unit tests of the generator, sce-rust-tests and sce-rust-scenarios: they
# start together and came to their peaks one after another, and are 14,051 MB
# together. Both were read with the generator in one crate, and none of the
# crates it is cut into is larger. No total says which compiles stood at a peak:
# scripts/measure_compile_peaks.py names them.
#
# The third command alone answers the question: every target the others ask for
# is one of its own. So it alone refuses a warning. The two before it print one
# and go on, for the third counts what was kept of their compiles like its own,
# and one run names every crate that warns. While each refused its own, a warning
# of a library hid those of every target the commands after it compile. It is said
# on cargo's command line, which no key of a compile cache holds
# (scripts/lib/rust_warnings.sh). The third goes on past a crate that does not
# compile, to what does not stand on it.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$SCE_REPO_ROOT/scripts/lib/workspace_features.sh"

sce_gate_tested -- cargo check --config 'build.warnings="warn"' --workspace --test the_machine_for_every_build_is_the_machine_of_this_build --features "$SCE_WORKSPACE_FEATURES" \
    || sce_gate_fail "cargo check --workspace --test the_machine_for_every_build_is_the_machine_of_this_build --features $SCE_WORKSPACE_FEATURES"
sce_gate_tested -- cargo check --config 'build.warnings="warn"' --workspace --lib --bins --examples --features "$SCE_WORKSPACE_FEATURES" \
    || sce_gate_fail "cargo check --workspace --lib --bins --examples --features $SCE_WORKSPACE_FEATURES"
sce_gate_tested -- cargo check --workspace --all-targets --keep-going --features "$SCE_WORKSPACE_FEATURES" \
    || sce_gate_fail "cargo check --workspace --all-targets --features $SCE_WORKSPACE_FEATURES"
