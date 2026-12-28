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
# ONE COMMAND COMPILES, SO THAT NOTHING WAITS FOR WHAT IT DOES NOT NEED. Cargo
# runs the compiles of a command beside each other wherever none needs the other's result.
# From 2026-12-26 to 2026-12-28 there were two commands and then three, which kept
# the generator's library, built for the build scripts that link it, from standing
# beside its own check: 9,867 and 4,775 MB while it was one crate. It is a crate
# for each of its parts now (docs/adr/0245), and the build of the largest needs
# 3.6 GB. Read on eight cores from nothing, the three took 837 s and needed
# 11,421 MB, and the one 575 s and 10,313.
#
# WHAT STOOD AT ITS PEAK is the check of sce-rust-scenarios beside the check of it
# with its unit tests, 5,013 MB of the 10,313, and the tests of
# sce-forge-conformance. scripts/measure_compile_peaks.py says it of a run;
# docs/adr/0196, the amendment of 2026-12-28 on this command, has the figures.
#
# It refuses a warning, as every build of a gate does, and `--keep-going` has it
# go on past a crate that warned or does not compile, to what does not stand on
# that one, so one run names them all.
#
# WHAT THE SECOND COMMAND IS FOR. Cargo warns of a crate among a package's
# `[dependencies]` that only its tests use, but a check of every target passes
# two of them: one that only the unit tests use, and one that a crate among the
# `[dev-dependencies]` takes too. Asked for no test it names both. It compiles
# nothing: what it asks for was made by the first, with the same features, since
# `--examples` has cargo count the `[dev-dependencies]` in as `--all-targets`
# does. It runs past a red first command, so one run says both.
#
# `not_the_compile_of_every_target` in tools/git-hooks/gate_registry.py holds the
# script to the two commands, and its self-test runs at the commit.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$SCE_REPO_ROOT/scripts/lib/workspace_features.sh"

status=0
sce_gate_tested -- cargo check --workspace --all-targets --keep-going --features "$SCE_WORKSPACE_FEATURES" \
    || status=$?
sce_gate_tested -- cargo check --workspace --lib --bins --examples --keep-going --features "$SCE_WORKSPACE_FEATURES" \
    || status=$?
if (( status != 0 )); then
    sce_gate_fail "a target of the workspace does not compile, or cargo or rustc warned"
fi
