#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Every rustc warning is refused in a build this repository's own checks run,
# and in no build a dependent runs (docs/adr/0053, the amendments of
# 2026-12-07 and 2026-12-27). Sourced; prints nothing.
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
# warning is one a commit made, and it is refused. A `[build]` table in
# .cargo/config.toml would reach a dependent too: a project that builds SCE
# with CMake runs cargo in this checkout, with its own compiler.
#
# HOW. CARGO_BUILD_WARNINGS=deny, cargo's `build.warnings` (stable since 1.97;
# rust-toolchain.toml pins a later release). The compiler is called as it is
# without it. Cargo prints each warning, builds what depends on the crate that
# warned, and ends in failure before it runs a test; it counts a warning it
# replays for a crate that was built before like a new one, so a kept build
# never passes what a new one refuses. A registry or git dependency is compiled
# with its lints capped, so it reaches only the crates of this checkout and the
# ones a check generates.
#
# Until 2026-12-27 it was `-D warnings` in CARGO_BUILD_RUSTFLAGS. A flag is part
# of what cargo and a compile cache know a build by, for the dependencies too,
# so a build with it and one without it shared nothing. A caller's RUSTFLAGS and
# a target's own rustflags (thumbv7em-none-eabihf in .cargo/config.toml)
# replaced it, so some builds of the checks denied nothing.
#
# WHO SAYS OTHERWISE says it itself: the `rust-version` gate, which holds that
# each package compiles with the oldest release it declares, whose warnings are
# not the pinned one's, says `warn`. A mutation round refuses no warning either
# (scripts/mutate): it asks whether a test notices a mutant, and a lint that
# refuses the mutant first answers nothing of the tests. It takes the variable
# out of what it starts. For its own builds it says so on cargo's command line
# (`--config 'build.warnings="warn"'`, which wins over the environment), because
# sccache hashes every variable named CARGO_*, all but four, and a round then
# shares the dependencies the gates compiled.
#
# Sourced by the gate library (every gate, so every hosted lane and every bx
# unit) and by the hosted steps that build the generator before a gate does.

export CARGO_BUILD_WARNINGS=deny
