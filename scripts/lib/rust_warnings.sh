#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Every rustc warning is an error in a build this repository's own checks run,
# and in no build a dependent runs (docs/adr/0053, the amendment of
# 2026-12-07). Sourced; prints nothing.
#
# WHY NOT IN THE SOURCE OR THE MANIFEST. A crate that denies warnings itself
# (`#![deny(warnings)]`, or a `[workspace.lints]` table that every member
# inherits) denies them in every build of it, a dependent's too. Cargo caps
# the lints of a registry or git dependency, but not of a path dependency, so
# a crate that builds `backends/rust/scenarios` from a checkout compiled
# `sce-build` under the workspace's `warnings = "deny"`, against its own
# lockfile. Its libxml 0.3.28 deprecated a constructor `sce-build` called,
# and a warning nothing in that crate could change failed its build (reported
# 2026-12-07). A new compiler release does the same with a lint it adds. In
# this repository both are pinned (rust-toolchain.toml, Cargo.lock), so here a
# warning is one a commit made, and it is refused.
#
# HOW. `-D warnings` joins CARGO_BUILD_RUSTFLAGS, which is `build.rustflags`:
# Cargo joins it with a config file's array and a `--config` one, and the
# mapping of scripts/lib/reproducible_paths.sh is given the same way. A
# caller's RUSTFLAGS and a target's own rustflags (thumbv7em-none-eabihf in
# .cargo/config.toml) replace it: the `rust-version` gate caps lints on
# purpose, and `nostd-mcu` runs clippy with `-D warnings` for that target.
# A registry or git dependency is compiled with its lints capped, so the flag
# reaches only the crates of this checkout and the ones a check generates.
#
# Sourced by the gate library (every gate, so every hosted lane and every bx
# unit), by the mutation harness, whose verdict on a mutant must be the one
# its gate reaches, and by the hosted steps that build the generator before a
# gate does, so the gate finds that build fresh rather than built with other
# flags. SCE_RUST_WARNINGS_DENIED marks it done, so a second source changes
# nothing and the flags stay in one order.

sce_deny_rust_warnings() {
    [[ -z "${SCE_RUST_WARNINGS_DENIED:-}" ]] || return 0
    export CARGO_BUILD_RUSTFLAGS="${CARGO_BUILD_RUSTFLAGS:+$CARGO_BUILD_RUSTFLAGS }-D warnings"
    export SCE_RUST_WARNINGS_DENIED=1
}

sce_deny_rust_warnings
