#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Put the pinned Kani together: the release bundle, unpacked as
# `cargo kani setup --use-local-bundle` unpacks it; the link `toolchain` it makes
# beside the bundle's programs, to the Rust release the bundle was built against;
# and the programs `bin/kani` and `bin/cargo-kani`.
#
#     kani.sh <version> <sources> <prefix> <scratch> <toolchain>
#
# Of <sources> it reads `kani.tar.gz`. <toolchain> is the dated nightly the pin
# names, to which the bundle is held; scripts/install_rust.sh installs it, and not
# this. What the other words are and who gives them is in ../install_tool.sh, "A
# TOOL'S PROCEDURE".
set -euo pipefail

if [[ $# -ne 5 ]]; then
    echo "usage: kani.sh <version> <sources> <prefix> <scratch> <toolchain>" >&2
    exit 2
fi
version="$1"
sources="$2"
prefix="$3"
scratch="$4"
toolchain="$5"

die() {
    echo "install/kani.sh: $*" >&2
    exit 1
}

# The host Kani's release bundle is built for, which the bundle's
# `rust-toolchain-version` names after the Rust release.
KANI_HOST="x86_64-unknown-linux-gnu"

# The programs `bin/kani` and `bin/cargo-kani`: the bundle's `kani-driver`, run
# as the proxy `cargo install kani-verifier` installs runs it (its `exec`): the
# bundle's programs first on the search path, `RUSTUP_TOOLCHAIN` naming the
# Rust release the bundle was built against, and no rustup toolchain's `lib` on
# the loader's path, where a `librustc_driver` of the same name would be loaded
# in place of the one `kani-compiler` was linked with. That Rust release's
# `bin`, through the link `toolchain`, is on the search path next, so no rustup
# proxy is reached; `kani-driver` runs its cargo through the same link. The
# driver takes a first argument `kani` as a call through cargo, so
# `bin/cargo-kani` gives it one when cargo has not.
kani_wrapper() {
    local mode="$1" through_cargo=""
    if [[ "$mode" == cargo ]]; then
        # shellcheck disable=SC2016 # expanded by the program written, not here
        through_cargo='[ "$1" = kani ] || set -- kani "$@"'
    fi
    cat <<EOF
#!/bin/sh
# Written by sce-build/src/formal/install/kani.sh: Kani $version on Rust $toolchain, with no rustup.
if [ "\$1" = --version ]; then
    echo "kani $version"
    exit 0
fi
$through_cargo
here="\$(dirname "\$(readlink -f "\$0")")/.."
kept=
saved="\$IFS"
IFS=:
set -f
for dir in \$LD_LIBRARY_PATH; do
    case "\$dir" in
        '' | */toolchains/*/lib | */toolchains/*/lib/) ;;
        *) kept="\${kept:+\$kept:}\$dir" ;;
    esac
done
set +f
IFS="\$saved"
if [ -n "\$kept" ]; then
    LD_LIBRARY_PATH="\$kept"
    export LD_LIBRARY_PATH
else
    unset LD_LIBRARY_PATH
fi
PATH="\$here/bin:\$here/toolchain/bin:\$PATH" RUSTUP_TOOLCHAIN="$toolchain-$KANI_HOST" exec "\$here/bin/kani-driver" "\$@"
EOF
}

[[ -n "${HOME:-}" ]] || die "HOME is not set, and the Rust release Kani runs on is kept under it"
mkdir "$scratch/unpacked"
tar -xzf "$sources/kani.tar.gz" -C "$scratch/unpacked" || die "tar could not unpack kani.tar.gz"
built="$scratch/unpacked/kani-$version"
for needed in bin/kani-driver bin/kani-compiler bin/cbmc rust-toolchain-version; do
    [[ -f "$built/$needed" ]] || die "kani.tar.gz holds no kani-$version/$needed"
done
bundled="$(<"$built/rust-toolchain-version")"
[[ "$bundled" == "$toolchain-$KANI_HOST" ]] ||
    die "kani.tar.gz was built against Rust $bundled, and its pin names $toolchain"
# Where scripts/install_rust.sh puts the release, never a rustup's:
# `kani-compiler` loads that release's compiler libraries through the link, and
# `kani-driver` runs its cargo.
ln -s "$HOME/.local/rust/$toolchain" "$built/toolchain"
kani_wrapper standalone >"$built/bin/kani"
kani_wrapper cargo >"$built/bin/cargo-kani"
chmod 0755 "$built/bin/kani" "$built/bin/cargo-kani"
mv -T "$built" "$prefix"
