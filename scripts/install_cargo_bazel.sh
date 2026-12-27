#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Install `cargo-bazel`, the program crate_universe resolves the crates of a Cargo.lock
# with, from the binary rules_rust publishes with each release.
#
#     scripts/install_cargo_bazel.sh [<release>]
#     scripts/install_cargo_bazel.sh --where
#
# The release is rules_rust's, the `bazel_dep` of MODULE.bazel. bx gives it as the
# argument, read from that line by `[platform.linux.tools.cargo-bazel]` in bx.toml; run
# without one, the script reads the same line. The digest is the one that release of the
# rules checks the program by, so what is installed here is what Bazel would download.
#
# `--where` downloads nothing: it prints the path of the program where it is installed
# with its digest, and ends with 1 where it is not. scripts/regen_bazel_crates.sh, which
# a landing runs, asks that.
#
# The binary goes to CARGO_BAZEL_ROOT/bin/cargo-bazel (default
# ~/.local/share/cargo-bazel/<release>).
#
# What it needs and does not install: curl and sha256sum, and access to
# github.com.
set -euo pipefail

# The SHA-256 of each binary this script may install, from `CARGO_BAZEL_SHA256S` of
# crate_universe/private/urls.bzl in the archive of that release of rules_rust
# (taken 2026-12-28). A release or an architecture with no line here is refused by name
# rather than downloaded unchecked: moving rules_rust in MODULE.bazel moves these lines,
# taken the same way, in the same commit.
CARGO_BAZEL_SHA256=(
    "0.75.0 cargo-bazel-x86_64-unknown-linux-gnu a09bd026e85674f47349b17a9bd6e34f9ca1db47b1248af4896f23722b1c21a6"
    "0.75.0 cargo-bazel-aarch64-unknown-linux-gnu 457e046f513372d83bc070c14d851fa83633932e5058c0fbb71a379710392de4"
)

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
where=false
if [[ "${1:-}" == --where ]]; then
    where=true
    shift
fi
release="${1:-}"
if [[ -z "$release" ]]; then
    release="$(sed -nE 's/^bazel_dep\(name = "rules_rust", version = "([0-9.]+)"\)$/\1/p' "$REPO_ROOT/MODULE.bazel")"
fi
if [[ ! "$release" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "install_cargo_bazel: '$release' is not a release of rules_rust such as 0.75.0" >&2
    exit 2
fi

case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) file="cargo-bazel-x86_64-unknown-linux-gnu" ;;
    Linux-aarch64) file="cargo-bazel-aarch64-unknown-linux-gnu" ;;
    *)
        echo "install_cargo_bazel: no cargo-bazel binary is known for $(uname -s) $(uname -m)" >&2
        exit 1
        ;;
esac
sum=""
for entry in "${CARGO_BAZEL_SHA256[@]}"; do
    if [[ "${entry% *}" == "$release $file" ]]; then
        sum="${entry##* }"
    fi
done
if [[ -z "$sum" ]]; then
    echo "install_cargo_bazel: no SHA-256 is recorded for $file of rules_rust $release; add its line to CARGO_BAZEL_SHA256" >&2
    exit 1
fi

CARGO_BAZEL_ROOT="${CARGO_BAZEL_ROOT:-$HOME/.local/share/cargo-bazel/$release}"
BIN="$CARGO_BAZEL_ROOT/bin/cargo-bazel"

# Whether the file `$1` has the recorded digest.
recorded() {
    [[ -f "$1" ]] && printf '%s  %s\n' "$sum" "$1" | sha256sum --check --status
}

if [[ "$where" == true ]]; then
    recorded "$BIN" || {
        echo "install_cargo_bazel: $BIN is not the cargo-bazel of rules_rust $release; scripts/install_cargo_bazel.sh installs it, as bx does ([platform.linux.tools.cargo-bazel] of bx.toml)" >&2
        exit 1
    }
    printf '%s\n' "$BIN"
    exit 0
fi
if recorded "$BIN"; then
    echo "the cargo-bazel of rules_rust $release is already installed at $BIN"
    exit 0
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
# `--retry` alone gives up on a connection the host resets.
curl --proto =https --tlsv1.2 -fsSL --retry 3 --retry-all-errors \
    "https://github.com/bazelbuild/rules_rust/releases/download/$release/$file" -o "$work/cargo-bazel"
if ! recorded "$work/cargo-bazel"; then
    echo "install_cargo_bazel: $file does not have the recorded SHA-256 $sum" >&2
    exit 1
fi
mkdir -p "$CARGO_BAZEL_ROOT/bin"
install -m 0755 "$work/cargo-bazel" "$BIN"

if ! "$BIN" --version >/dev/null; then
    echo "install_cargo_bazel: $BIN does not run here" >&2
    exit 1
fi
echo "the cargo-bazel of rules_rust $release installed at $BIN"
