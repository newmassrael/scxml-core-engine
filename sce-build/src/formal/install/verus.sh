#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Put the pinned Verus together: the release's archive for Linux on x64, and the
# program `bin/verus`, which runs it on the Rust release it was built with.
#
#     verus.sh <version> <sources> <prefix> <scratch> <toolchain>
#
# Of <sources> it reads `verus.zip`. <toolchain> is the Rust release the pin
# names, which scripts/install_rust.sh installs, and not this. What the other
# words are and who gives them is in ../install_tool.sh, "A TOOL'S PROCEDURE". It
# needs unzip.
set -euo pipefail

if [[ $# -ne 5 ]]; then
    echo "usage: verus.sh <version> <sources> <prefix> <scratch> <toolchain>" >&2
    exit 2
fi
version="$1"
sources="$2"
prefix="$3"
scratch="$4"
toolchain="$5"

die() {
    echo "install/verus.sh: $*" >&2
    exit 1
}

# The program `bin/verus`: Verus run on the Rust release it was built with, at
# the place scripts/install_rust.sh puts every declared release, with no
# rustup, which Verus asks for its release unless told not to. It answers
# `--version` by itself, so a check of an installation asks nothing of that
# release.
verus_wrapper() {
    cat <<EOF
#!/bin/sh
# Written by sce-build/src/formal/install/verus.sh: Verus $version on Rust $toolchain, with no rustup.
if [ "\$1" = --version ]; then
    echo "verus $version"
    exit 0
fi
rust="\$HOME/.local/rust/$toolchain"
VERUS_USE_RUSTUP=0 LD_LIBRARY_PATH="\$rust/lib" exec "\$(dirname "\$(readlink -f "\$0")")/../verus" --sysroot "\$rust" "\$@"
EOF
}

# unzip keeps each file's mode.
mkdir "$scratch/unpacked"
unzip -q "$sources/verus.zip" -d "$scratch/unpacked" || die "unzip could not unpack verus.zip"
built="$scratch/unpacked/verus-x86-linux"
[[ -f "$built/verus" ]] || die "verus.zip holds no verus-x86-linux/verus"
mkdir -p "$built/bin"
verus_wrapper >"$built/bin/verus"
chmod 0755 "$built/bin/verus"
mv -T "$built" "$prefix"
