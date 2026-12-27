#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: clippy-check.yml
#
# Every workspace package declares the oldest Rust it builds with, and builds
# with it.
#
# `rust-version` is a claim made to whoever depends on the package: cargo
# refuses an older toolchain with that number, and clippy measures its
# `incompatible_msrv` and `manual_*` lints against it. A package that declares
# none is judged against whatever toolchain lints it. That is how `sce-build`
# came to need Rust 1.87 with nothing saying so: clippy on a current stable
# asked for `is_multiple_of` (`manual_is_multiple_of`), the code took it, and a
# consumer pinned to 1.85 met E0658 in five places (reported 2026-10-20). A
# declared number nothing builds with goes stale the same way: the same day the
# workspace's 1.75 could not even be read by Cargo 1.75, because a dependency's
# manifest is in the 2024 edition.
#
# So each package is built with exactly the toolchain it declares. Cargo
# itself refuses a dependency that declares a newer Rust, and rustc refuses the
# package's own use of a newer API. What is built is what a dependent gets by
# default: the library and binaries with default features, against the
# committed lockfile, for the runner's target. Not every feature at once: what
# a declared number promises a dependent is the build it gets by default, and
# a build without one of `sce-rust-runtime`'s default features is a build no
# dependent gets unasked. A dependency only another target compiles is not
# checked here; reading the lockfile instead would have to evaluate every
# target's `cfg` and each package's own features, and the first attempt at it
# (2026-10-20) charged `sce-forge-runtime` for `loom`, which only its
# `cfg(loom)` test build compiles. Lints are capped to warnings, and a warning
# refuses nothing: an older rustc warns differently from the pinned one, by
# whose warnings the other gates hold the workspace
# (scripts/lib/rust_warnings.sh), and the claim checked here is that the
# package compiles.
#
# The release a declaration names is `x.y.0` for `rust-version = "x.y"`: the
# oldest compiler it admits, which is the one that holds it to its word. Each
# is a toolchain of its own in bx.toml (`[platform.linux.tools.rust-msrv-*]`),
# which a build machine has before this gate is placed there; the registry's
# self-test holds those tables to the declarations below. The gate installs
# none of them (`sce_gate_require_rust` in lib.sh says why).
#
# Each build runs that toolchain's own cargo and rustc, first on PATH, and no
# rustup proxy: rust-toolchain.toml, which pins the release every other build
# of the tree runs on, is read only by a proxy, so it never stands in for the
# release a package declares.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# `version<TAB>package` for every workspace member, `-` for one that declares
# nothing.
declarations="$(cargo metadata --no-deps --format-version 1 | python3 -I -c '
import json, sys
metadata = json.load(sys.stdin)
members = set(metadata["workspace_members"])
for package in metadata["packages"]:
    if package["id"] in members:
        print("%s\t%s" % (package.get("rust_version") or "-", package["name"]))
')" || sce_gate_fail "cargo metadata did not list the workspace"
[[ -n "$declarations" ]] || sce_gate_fail "cargo metadata listed no workspace member"

undeclared="$(awk -F'\t' '$1 == "-" { print $2 }' <<<"$declarations" | sort)"
if [[ -n "$undeclared" ]]; then
    sce_gate_fail "these packages declare no rust-version, so nothing says which Rust they need: $(tr '\n' ' ' <<<"$undeclared")"
fi

source "$SCE_REPO_ROOT/scripts/lib/rust_toolchains.sh"

# The packages that declare one version, checked with its release.
check_declared() {
    local version="$1" packages=() declared name release
    while IFS=$'\t' read -r declared name; do
        [[ "$declared" == "$version" ]] && packages+=(-p "$name")
    done <<<"$declarations"
    release="$(sce_rust_msrv_release "$version")" \
        || sce_gate_fail "rust-version \"$version\" is not a release (x.y or x.y.z): ${packages[*]}"
    sce_gate_step "Rust $release: ${packages[*]}"
    sce_gate_require_rust "$release"
    CARGO_BUILD_WARNINGS=warn RUSTFLAGS="--cap-lints warn" PATH="$SCE_GATE_RUST_BIN:$PATH" cargo check --locked --lib --bins \
        --target-dir "target/rust-version/$version" "${packages[@]}" \
        || sce_gate_fail "a package that declares rust-version $version does not build with Rust $release"
}

for version in $(cut -f1 <<<"$declarations" | sort -uV); do
    sce_gate_part "$version" check_declared "$version"
done
