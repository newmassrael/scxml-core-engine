#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: clippy-check.yml
#
# cargo clippy over the workspace (mirror of clippy-check.yml).
#
# clippy-check.yml delegates here rather than restating the command, so
# the lint set has one spelling for both callers. The lint set is
# version-sensitive: a stale local `stable` passed locally and broke CI on
# a newly-stabilised lint (the unnecessary_sort_by / collapsible_match
# drift that motivated this gate), and on 2026-11-14 the runners' `stable`
# moved to 1.100 and turned main red with no commit. So every caller runs
# the one release rust-toolchain.toml pins: CI through
# .github/actions/install-rust, a gate unit through the runner, which puts
# that release first on PATH before any gate starts.
#
# The features the sweep turns on are part of the target selection, and
# scripts/lib/workspace_features.sh says why of each: the list is shared with
# the gate `workspace-compiles`, so a landing compiles the targets this lints.
#
# ONE RUN NAMES EVERY LINT. No lint ends a compile, and `--keep-going` has cargo
# lint what stands above a crate that has one before it refuses the run
# (scripts/lib/rust_warnings.sh, "A LINT").

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$SCE_REPO_ROOT/scripts/lib/workspace_features.sh"

sce_gate_tested -- cargo clippy --workspace --all-targets --keep-going --features "$SCE_WORKSPACE_FEATURES" -- --cap-lints warn \
    || sce_gate_fail "cargo clippy --workspace --all-targets --features $SCE_WORKSPACE_FEATURES"
