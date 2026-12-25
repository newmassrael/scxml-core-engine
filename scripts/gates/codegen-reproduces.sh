#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: codegen-reproduces.yml
#
# Two builds of the generator, of one commit in two checkouts, are one file.
#
# A landing builds the generator once and hands it to every run that reads it:
# the product of the action `sce-codegen` of bx.toml, made by
# scripts/build_codegen_product.sh, whose head says that its bytes rest on the
# sources alone. Each such run is keyed on those bytes. The action makes the
# product in one copy (`reproducible = false`), so nothing in a landing compares
# two, and that sentence of the script is checked here (docs/adr/0097, the
# amendment "the generator is built once for a landing").
#
# What differs between the two builds is what the bytes must not rest on:
#
#   - the checkout, by its path and the path's length;
#   - Cargo's home, so every dependency is unpacked and compiled at another path;
#   - the time;
#   - the state of an earlier build: each starts from an empty `target/`.
#
# What does not differ is the machine: its toolchain, linker and libraries are
# the image's. A difference that only another machine shows is one bx reports
# where it makes a kept product again as a sample (`bx --explain-product`, bx RFC
# 0105, 4.12), and holds nothing up for.
#
# Neither build may take an object from the other, or the second repeats the
# first's bytes whatever the sources do. So no compiler wrapper is let in (the
# compile cache of the hosted lanes is one), and no `target/` is shared. The rest
# of what the gate library sets for a Rust build is taken out as well: the action
# runs the script without it, and the script maps the home it is given.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

PRODUCT_SCRIPT=scripts/build_codegen_product.sh
source "$SCE_REPO_ROOT/scripts/lib/sce_codegen.sh"

# What a build of the product is not given: git's own words for the repository
# of this run, since each checkout is another, and every setting of a Rust build.
NOT_GIVEN=()
for name in GIT_DIR GIT_WORK_TREE GIT_COMMON_DIR GIT_INDEX_FILE \
        SCE_CARGO_HOME_MAPPED SCE_RUST_WARNINGS_DENIED \
        RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS \
        CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR \
        CARGO_BUILD_RUSTC_WRAPPER CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER \
        HOST_CFLAGS TARGET_CFLAGS HOST_CXXFLAGS TARGET_CXXFLAGS; do
    NOT_GIVEN+=(-u "$name")
done

host="$(rustc -vV 2>/dev/null | sed -n 's/^host: //p')" || host=""
[[ -n "$host" ]] || sce_gate_cannot_run "rustc names no host to fetch the dependencies for"

scratch="$(mktemp -d)"
FIRST_CHECKOUT="$scratch/a"
SECOND_CHECKOUT="$scratch/checkouts/at/a/longer/path/b"
# The checkouts first: git forgets one while its directory is still there.
forget_checkouts() {
    local checkout
    for checkout in "$FIRST_CHECKOUT" "$SECOND_CHECKOUT"; do
        git worktree remove --force "$checkout" 2>/dev/null || true
    done
    rm -rf "$scratch"
}
sce_gate_on_exit forget_checkouts

# Build HEAD in a checkout of its own with a Cargo home of its own, and keep the
# program: `build_apart <checkout> <cargo home> <where the program goes>`.
build_apart() {
    local checkout="$1" home="$2" kept="$3"
    mkdir -p "$home" "$(dirname "$checkout")"
    git worktree add --detach --quiet "$checkout" HEAD \
        || sce_gate_cannot_run "could not check HEAD out at $checkout"
    # Fetched before the build, which then reads no network: a registry that does
    # not answer is no verdict about the generator.
    env "${NOT_GIVEN[@]}" CARGO_HOME="$home" \
        cargo fetch --locked --target "$host" --manifest-path "$checkout/Cargo.toml" \
        || sce_gate_cannot_run "could not fetch what Cargo.lock names"
    # An empty wrapper is Cargo's word for none, over any configuration file.
    (cd "$checkout" && env "${NOT_GIVEN[@]}" CARGO_HOME="$home" CARGO_NET_OFFLINE=true \
        RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= bash "$PRODUCT_SCRIPT") \
        || sce_gate_fail "$PRODUCT_SCRIPT failed in a checkout of HEAD at $checkout (above)"
    mv "$checkout/$SCE_CODEGEN_PRODUCT" "$kept" \
        || sce_gate_fail "$PRODUCT_SCRIPT ended with no program at $SCE_CODEGEN_PRODUCT"
    # Before the next build, which needs the room of this one's `target/`.
    git worktree remove --force "$checkout" \
        || sce_gate_cannot_run "could not remove the checkout at $checkout"
}

sce_gate_step "the generator, built from HEAD in one checkout"
build_apart "$FIRST_CHECKOUT" "$scratch/cargo-a" "$scratch/first"
sce_gate_step "the generator, built from HEAD in another, under another Cargo home"
build_apart "$SECOND_CHECKOUT" "$scratch/homes/at/a/longer/path/cargo-b" "$scratch/second"

if ! cmp -s "$scratch/first" "$scratch/second"; then
    git hash-object --no-filters "$scratch/first" "$scratch/second" >&2 || true
    where="$(cmp "$scratch/first" "$scratch/second" 2>&1 || true)"
    sce_gate_fail "two builds of the generator from one commit are two files ($where). Something that is no source came into its bytes: a path, the time, or an order that changes from run to run (a build script or a macro that walks a hash map). Every run that is given the generator is keyed on those bytes, so it starts again each time the generator is built. scripts/build_codegen_product.sh says what it keeps out of them, and how"
fi
sce_gate_step "both builds are one file of $(wc -c <"$scratch/first" | tr -d ' ') bytes"
