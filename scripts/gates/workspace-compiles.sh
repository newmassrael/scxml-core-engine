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
# TWO COMMANDS, SO THAT THE LARGEST COMPILES DO NOT STAND TOGETHER. A check of
# the workspace compiles the library of sce-build in three forms: built, for the
# build scripts that link it, checked, and checked with its unit tests. Their
# peaks were 9,867, 4,775 and 6,404 MB on 2026-12-26 (docs/adr/0196, the
# amendment of that day on this gate). One command starts all three as soon as
# what they depend on is there, and needed up to 15,842 MB. So the first command
# compiles what no test is part of, the build with it, and the second finds that
# done and compiles the tests.
#
# WHAT IT RESTS ON. The plain check still starts beside the build, and has to be
# over before the build's code generation reaches its peak. On two cores it was
# over 46 s before. A check that takes longer, or a build whose code generation
# starts earlier, puts its peak on top of the build's, 14,642 MB together, and no
# total says that this is what happened: scripts/measure_compile_peaks.py names
# what stood at the peak.
#
# The first asks for the examples as well, and not for their own sake: cargo
# turns on the features the dev-dependencies ask for only where a target that
# may use them is asked for. Without one, 17 packages of the workspace resolve to
# other features than in the second command (cargo tree, 2026-12-26), and would
# be compiled again there with all that depends on them.
#
# The second command alone answers the question: every target the first asks for
# is one of its own.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$SCE_REPO_ROOT/scripts/lib/workspace_features.sh"

sce_gate_tested -- cargo check --workspace --lib --bins --examples --features "$SCE_WORKSPACE_FEATURES" \
    || sce_gate_fail "cargo check --workspace --lib --bins --examples --features $SCE_WORKSPACE_FEATURES"
sce_gate_tested -- cargo check --workspace --all-targets --features "$SCE_WORKSPACE_FEATURES" \
    || sce_gate_fail "cargo check --workspace --all-targets --features $SCE_WORKSPACE_FEATURES"
