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
# `--features cli` is part of the target selection, not a flavour of it.
# `--all-targets` asks for every target the feature set ALLOWS, and cargo
# drops one whose `required-features` are unmet without building it and
# without reporting a skip. Measured 2026-09-02, on the commit that first
# declared those features: clippy saw 135 of sce-build's integration
# targets and none of the 53 that spawn `sce-codegen` — including 25 it
# had been linting the day before, which the declaration silently took
# away. `cli_feature_gating` is what fails if this flag goes missing
# again.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

#
# `sce-rust-mesh/wss` for the same reason: the WebSocket binding is a
# non-default feature, and a module behind one is not compiled — let alone
# linted — by a sweep that does not ask for it.
#
# `sce-forge-conformance/alloc` for the same reason again: every test target
# of that crate is `#![cfg(feature = "alloc")]`, and those targets compile the
# generator's Rust for each forge kind. Without the feature they compile to
# nothing, and 89 lints in generated procedure, filter, timer, lookup and
# validator code went unseen until a sweep with every feature found them.
#
# `sce-build/remote-cache` and `sce-build/ffi` once more: the fleet's action
# cache client and the C-callable lowering are off by default, and on
# 2026-12-04 a sweep with every feature found a `result_large_err` in the
# cache client that had been there since the day it landed (2026-11-17).
features=cli,sce-rust-mesh/wss,sce-forge-conformance/alloc,sce-build/remote-cache,sce-build/ffi
sce_gate_tested -- cargo clippy --workspace --all-targets --features "$features" -- -D warnings \
    || sce_gate_fail "cargo clippy --workspace --all-targets --features $features"
