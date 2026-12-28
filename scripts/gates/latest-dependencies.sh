#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: latest-dependencies.yml
#
# The workspace against the newest release of each dependency its manifests
# admit (docs/adr/0053, the amendment of 2026-12-07).
#
# Every other check builds with Cargo.lock, which pins one release of each
# dependency, so a requirement admits releases nothing here was built with.
# A dependent resolves a lock of its own and gets the newest release a
# requirement admits. On 2026-12-07 that was libxml 0.3.28 for a crate that
# took `backends/rust/scenarios` by path, where this tree's lock still held
# 0.3.8: 0.3.26 had deprecated the constructor `sce-build` called, and the
# dependent met the warning first. So this gate moves the lock to the newest
# semver-compatible release of every dependency (`cargo update`), checks
# every target of the workspace with every rustc warning denied (as in every
# gate, scripts/lib/rust_warnings.sh), and runs the
# library and binary unit tests against them. Not the integration suites:
# they hold the tree to what it commits, and the outputs keyed by the
# committed lock among them (docs/adr/0097) move with any other lock.
#
# `cargo check` and not `cargo build`: a warning and an error of the compiler
# are said by both, and what a build adds is a linked program for each of the
# integration suites this gate does not run. Until 2026-12-25 it built them,
# and the hosted runner did not hold that: it was shut down in the middle of
# the build, or its disk was full before the unit tests began.
#
# A red here is a release a requirement admits that the tree does not build or
# pass with: raise the requirement past it and fix the code for the release,
# or bound the requirement below it and say why beside it.
#
# The checkout's Cargo.lock is put back when the gate ends, however it ends,
# and the build has a target directory of its own, so neither the tree nor
# the builds that share `target/` meet the moved lock.
#
# The verdict reads the registry's index as it stands the day the gate runs,
# so no cache keeps it and no landing runs it: latest-dependencies.yml runs it
# on a schedule and when a manifest changes.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

kept_lock="$(mktemp)"
cp "$SCE_REPO_ROOT/Cargo.lock" "$kept_lock"
printf -v put_back 'cp %q %q && rm -f %q' "$kept_lock" "$SCE_REPO_ROOT/Cargo.lock" "$kept_lock"
sce_gate_on_exit "$put_back"

target_dir=target/latest-dependencies
# The workspace suite's feature set, as `workspace-tests` names it: the
# generator's command line and the WebSocket binding are behind features, and a
# target whose `required-features` are unmet is left out without a word.
source "$SCE_REPO_ROOT/scripts/lib/workspace_features.sh"

sce_gate_step "Cargo.lock moved to the newest compatible release of each dependency"
cargo update \
    || sce_gate_cannot_run "cargo update could not resolve the newest compatible releases"

part_check() {
    sce_gate_step "every target checked against them, every rustc warning denied"
    sce_gate_tested -- cargo check --workspace --all-targets --features "$SCE_WORKSPACE_SUITE_FEATURES" \
        --target-dir "$target_dir" \
        || sce_gate_fail "cargo check --workspace --all-targets --features $SCE_WORKSPACE_SUITE_FEATURES, newest compatible dependencies"
}

# Every failure and not the first alone, at which `cargo test` ends and says
# nothing of the crates after it: nobody waits here for the first, and the next
# run is a week away.
#
# The libraries and the programs in a command each, since cargo judges what one
# that names both depends on, off targets that cannot say it
# (scripts/lib/rust_warnings.sh). Both select the same packages and features, so
# the second compiles again nothing the first did. The unit tests are linked, so
# they are built without debug information, as the lane that runs the whole suite
# builds them (rust-workspace-tests.yml).
part_library_tests() {
    export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
    sce_gate_run_suite "the unit tests of the libraries, newest compatible dependencies" \
        cargo test --workspace --lib --no-fail-fast --features "$SCE_WORKSPACE_SUITE_FEATURES" --target-dir "$target_dir"
}

part_program_tests() {
    export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
    sce_gate_run_suite "the unit tests of the programs, newest compatible dependencies" \
        cargo test --workspace --bins --no-fail-fast --features "$SCE_WORKSPACE_SUITE_FEATURES" --target-dir "$target_dir"
}

sce_gate_parts check library_tests program_tests
