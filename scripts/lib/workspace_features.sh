# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The features the workspace is built with, in one place: a list for a check of
# every target of it, and a list for a run of its tests.
#
# THE CHECK. Two gates compile every target of every member:
# `workspace-compiles`, which the landing queue judges (cargo check), and
# `clippy`, which hosted CI audits after landing (cargo clippy). Each names
# this list, so what a landing finds to compile is what the lint of main
# compiles: with two lists, a target only one of them turned on would be one the
# other never built, and it would say so nowhere.
#
# `cli` is part of the target selection, not a flavour of it.
# `--all-targets` asks for every target the feature set ALLOWS, and cargo
# drops one whose `required-features` are unmet without building it and
# without reporting a skip. Measured 2026-09-02, on the commit that first
# declared those features: clippy saw 135 of sce-build's integration
# targets and none of the 53 that spawn `sce-codegen` — including 25 it
# had been linting the day before, which the declaration silently took
# away. `cli_feature_gating` is what fails if this feature goes missing
# again.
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
#
# THE SUITE. `workspace-tests` runs the workspace's tests with a list of its
# own, and names it in every command it runs. Cargo compiles a crate again for
# another selection of packages or features, though its own source and features
# are the same, since the features of what it depends on are decided by
# everything the command selects. Until 2026-12-26 the gate ran the product
# line's crate with `-p` and its own features alone, and that built the
# generator's library a fifth time: 286 s of run 51775086988. So a command that
# runs a part of the suite selects the workspace, names this list, adds to it no
# more than features of the crate it is about, and names the test targets it is
# about. `hook_ci_parity` holds the gate to that. `latest-dependencies` runs the
# unit tests of the same suite.
#
# Sourced, not executed.

SCE_WORKSPACE_FEATURES=cli,sce-rust-mesh/wss,sce-forge-conformance/alloc,sce-build/remote-cache,sce-build/ffi
SCE_WORKSPACE_SUITE_FEATURES=cli,sce-rust-mesh/wss
