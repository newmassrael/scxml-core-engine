#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Single source of truth for locating the sce-codegen binary from shell.
# Source it, then call `sce_codegen_require`:
#
#   REPO_ROOT="$(git rev-parse --show-toplevel)"
#   source "$REPO_ROOT/scripts/lib/sce_codegen.sh"
#   CODEGEN="$(sce_codegen_require "$REPO_ROOT")"
#
# A generator the run was GIVEN comes first (`SCE_CODEGEN_PRODUCT`, below):
# one built once, elsewhere, for every run that reads it. It is used only when
# it answers that it was built from the sources of this tree
# (`sce_codegen_given`); any other answer sends the search on to the builds of
# this checkout, so a given generator can save a build and never replace one.
#
# Among those the search order is debug first, release second — the same order
# cmake/SCEFindCodegen.cmake, the Gradle builds and the Python harness
# use, which send their reader here for the reason. Debug leads because every
# build of the program in this repository writes it there: cargo's `dev`
# profile, a cargo test's, and the build of the one a landing is given
# (scripts/build_codegen_product.sh). Which of the two wrote it moves its speed
# and not a byte it writes: a plain build compiles it at level 0 and a test's at
# level 1 (Cargo.toml, over `[profile.dev.package.sce-build]`, with what each was
# measured to give). A release build would compile it and every crate under it
# again, since cargo takes no crate of a build at another level.
# Release stays in the search path so a tree still holding an older release
# build keeps working, and it is looked at second so a stale binary cannot
# outrank a fresh one.
#
# Every consumer resolves both profiles rather than naming one, because
# naming one is what broke: the profile is a build-layout detail that
# was spelled out independently at ~100 sites across five languages,
# and moving it moved only some of them. `codegen_binary_resolution.rs`
# fails if a profile-specific path reappears outside the four locators.
#
# The other three locators do not look for a given generator. A CMake tree
# keeps the path it was configured with in its cache, and a Gradle build and
# the Python harness run cargo themselves, so what serves them is a generator
# in cargo's own place: `sce_codegen_require_built` provides that one.

# The generator this file builds keeps Cargo's home out of its bytes, as every
# gate's build does (the reasons are in the file sourced here), and so does every
# later Rust build of the script that sources this file.
source "$(dirname "${BASH_SOURCE[0]}")/reproducible_paths.sh"

# Where a run finds a generator it was given, under the checkout's root. git
# ignores the directory and cargo never writes there.
SCE_CODEGEN_PRODUCT="bin/sce-codegen"

# Print the path of the generator this run was given, when there is one and it
# was built from the sources under the root; return 1 otherwise. A given one
# that is not used is named on stderr with what it answered (the witness's
# words, or the loader's where it does not run on this machine): the search
# goes on from it to a build, which is then a cost with a reason.
sce_codegen_given() {
    local root="${1:-$(git rev-parse --show-toplevel)}"
    local given="$root/$SCE_CODEGEN_PRODUCT" answer
    [[ -x "$given" ]] || return 1
    if answer="$("$given" verify-generator --root "$root" 2>&1)"; then
        printf '%s\n' "$given"
        return 0
    fi
    echo "note: $given is not the generator of the sources under" >&2
    echo "  $root, so it is not used: $answer" >&2
    return 1
}

# Print the path of the sce-codegen binary cargo built in this checkout, or
# return 1.
sce_codegen_built() {
    local root="${1:-$(git rev-parse --show-toplevel)}"
    local candidate
    for candidate in "$root/target/debug/sce-codegen" \
                     "$root/target/release/sce-codegen"; do
        if [[ -x "$candidate" ]]; then
            printf '%s\n' "$candidate"
            return 0
        fi
    done
    return 1
}

# Print the path of an existing sce-codegen binary, or return 1: the given one
# first, then this checkout's own. Whether it was built from these sources is
# `sce_codegen_current`'s question.
sce_codegen_path() {
    local root="${1:-$(git rev-parse --show-toplevel)}"
    if [[ -x "$root/$SCE_CODEGEN_PRODUCT" ]]; then
        printf '%s\n' "$root/$SCE_CODEGEN_PRODUCT"
        return 0
    fi
    sce_codegen_built "$root"
}

# Print the path of the binary cargo built in this checkout when it was built
# from these sources, building nothing; fail otherwise.
sce_codegen_built_current() {
    local root="${1:-$(git rev-parse --show-toplevel)}"
    local path
    path="$(sce_codegen_built "$root")" || return 1
    "$path" verify-generator --root "$root" >/dev/null 2>&1 || return 1
    printf '%s\n' "$path"
}

# Print the path of an sce-codegen binary built from these sources, building
# nothing; fail when neither the given place nor a profile holds one. A caller
# that must not build, as a commit hook must not, asks this alone and says what
# it left unread.
sce_codegen_current() {
    local root="${1:-$(git rev-parse --show-toplevel)}"
    sce_codegen_given "$root" || sce_codegen_built_current "$root"
}

# Succeed where a build of the generator has been placed by something that
# owns the machine's cores: inside a bx run (`BX_GRANT_CORES`, which bx sets
# in the environment of every command it runs, docs/rfc/0042 of bx, and
# which `scripts/gate` hands into an image), or on a hosted runner
# (`GITHUB_ACTIONS`, which the runner sets, and which `scripts/gate` hands
# in too). Anywhere else the machine is a developer's, where nothing placed
# the build and nothing bounds it.
sce_codegen_on_a_build_machine() {
    [[ -n "${BX_GRANT_CORES:-}" || "${GITHUB_ACTIONS:-}" == "true" ]]
}

# Print the path of an sce-codegen binary built from these sources, building
# one only on a build machine (`sce_codegen_on_a_build_machine`); anywhere
# else, with none built, refuse and say how to run the command where it is
# built. The arguments after the root are that command, as it would be given
# to bx.
#
# For a caller that only reads what the generator writes, and so has no build
# of its own to amortize the generator's over: `scripts/mutate --check`,
# which materializes a tree to check the cases that name it. Measured
# 2026-12-23: a `--check` on a laptop with no generator built went through
# `sce_codegen_require`, built sce-codegen there with every core cargo saw,
# and held the machine at load 150 for 30 minutes.
sce_codegen_require_where_built() {
    local root="$1"
    shift
    local path
    if path="$(sce_codegen_current "$root")"; then
        printf '%s\n' "$path"
        return 0
    fi
    if sce_codegen_on_a_build_machine; then
        sce_codegen_require "$root"
        return
    fi
    echo "error: no sce-codegen built from the sources under $root, and this is" >&2
    echo "  no build machine (neither BX_GRANT_CORES nor GITHUB_ACTIONS says one" >&2
    echo "  placed this run), so it is not built here. Run it where it is built:" >&2
    echo "  bx -- $*" >&2
    return 1
}

# Print the path of the sce-codegen binary: the one this run was given, when
# it was built from these sources, else this checkout's own, which is built
# when it has none that was (`sce_codegen_require_built`).
sce_codegen_require() {
    local root="${1:-$(git rev-parse --show-toplevel)}"
    sce_codegen_given "$root" || sce_codegen_require_built "$root"
}

# Print the path of this checkout's own sce-codegen binary, in the place cargo
# puts it, building it when no profile holds one *or when the one it holds was
# built from other sources*. For a caller whose next step finds the generator
# there itself (a CMake tree's configure), and what `sce_codegen_require`
# falls back to. Build output goes to stderr so the path stays the only thing
# on stdout and `$(...)` capture stays usable.
#
# "Or when the one it holds was built from other sources" is the whole
# difference between a regeneration and a re-stamp. This helper used to
# hand back whatever binary existed, so `regen_all_committed_trees.sh`
# refreshed the W3C trees with a generator predating the very edit being
# regenerated for — and then rebuilt, mid-script, for a later phase that
# happened to go through cargo, leaving one commit holding trees from two
# different generators. The binary carries a witness for exactly this
# question and `verify-generator` reads it (`cmake/SCEFindCodegen.cmake`
# already asks it at configure time); asking it here costs one process
# and makes "regenerate and expect no diff" true of a tree whose sources
# just moved.
#
# A script-engine selection is no business of this file: a declared tree takes
# it as `materialize <tree> --script-engine <language>`, which gives it to
# every generation of the tree (ADR 0097).
sce_codegen_require_built() {
    local root="${1:-$(git rev-parse --show-toplevel)}"
    local path
    if path="$(sce_codegen_built_current "$root")"; then
        printf '%s\n' "$path"
        return 0
    fi
    # The build below produces the debug binary only, and `sce_codegen_built`
    # searches debug first and release second — so a release binary left by
    # an older tree would be found *after* this build and never used. It
    # would be used, though, if this build failed to produce anything, and
    # on a CI runner with a restored cache it is the stale one. Dropping it
    # first is what the workflows that spell this build out do; a caller
    # that reaches the binary through this helper gets the same guarantee
    # rather than inheriting the risk the workflow step was written to
    # avoid.
    sce_codegen_drop_stale_release "$root"
    # A build that FAILED is a refusal, not a reason to look for a binary. The
    # search below finds whatever `target/` still holds, and after a failed build
    # that is the generator of the tree before the edit: a regeneration run with
    # it writes the output of the OLD sources and reads as a success. Measured
    # 2026-10-15 on a mutation round whose edit left a `format!` argument unused:
    # the generator did not compile, the regeneration ran with the previous
    # binary, every generated file came out unchanged, and the round reported
    # "every test binary is byte-identical" instead of the compiler's refusal.
    if ! (cd "$root" && cargo build --bin sce-codegen --features cli -p sce-build) >&2; then
        echo "error: the sce-codegen build failed, so no generator agrees with the sources" >&2
        echo "  under $root; a binary left by an earlier build is not used in its place." >&2
        return 1
    fi
    if path="$(sce_codegen_built "$root")"; then
        printf '%s\n' "$path"
        return 0
    fi
    echo "error: sce-codegen not found under $root/target/{debug,release} and" >&2
    echo "  the build produced no binary. Build it with:" >&2
    echo "  cargo build --bin sce-codegen --features cli -p sce-build" >&2
    return 1
}

# Delete a release binary that the build about to run will not produce.
#
# Call this before a step that builds the debug profile alone while a
# restored cache may still hold `target` from an earlier run. Release is
# second in the search order above, so a stale release binary cannot
# outrank a fresh debug one — but a debug-only build that finds no debug
# binary yet leaves release as the only candidate, and every locator
# would then hand out a binary predating the checkout. That is how CI
# once ran a generator older than a filter its own templates use and
# failed with "unknown filter: unsupported" against a self-consistent
# source tree.
#
# It lives here because this file is one of the four locators allowed to
# know that `target/release` can hold a binary at all. Spelling the path
# into each workflow instead is what `codegen_binary_resolution.rs`
# forbids, and for the reason the header describes: a build-layout
# detail repeated across files moves at some of them and not the rest.
sce_codegen_drop_stale_release() {
    local root="${1:-$(git rev-parse --show-toplevel)}"
    rm -f "$root/target/release/sce-codegen"
}
