#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Put the pinned CBMC together: the release's package for Ubuntu 24.04 on x64,
# unpacked and never installed. Its `usr/` is kept, and the program `bin/cbmc`
# runs what it holds. Its programs ask the system for the C and C++ runtimes, and
# for gcc, which preprocesses the C they read, as the package's dependencies say.
#
#     cbmc.sh <version> <sources> <prefix> <scratch>
#
# Of <sources> it reads `cbmc.deb`. What the words are and who gives them is in
# ../install_tool.sh, "A TOOL'S PROCEDURE". It needs dpkg-deb.
set -euo pipefail

if [[ $# -ne 4 ]]; then
    echo "usage: cbmc.sh <version> <sources> <prefix> <scratch>" >&2
    exit 2
fi
version="$1"
sources="$2"
prefix="$3"
scratch="$4"

die() {
    echo "install/cbmc.sh: $*" >&2
    exit 1
}

# The program `bin/cbmc`: the package's program, with the package's other
# programs (goto-cc, goto-instrument, goto-harness) first on the search path, so
# a step of a harness that calls one runs the release's and not a machine's. It
# answers `--version` by itself.
cbmc_wrapper() {
    cat <<EOF
#!/bin/sh
# Written by sce-build/src/formal/install/cbmc.sh: CBMC $version, run with the programs of its package.
if [ "\$1" = --version ]; then
    echo "cbmc $version"
    exit 0
fi
here="\$(dirname "\$(readlink -f "\$0")")/.."
PATH="\$here/usr/bin:\$PATH" exec "\$here/usr/bin/cbmc" "\$@"
EOF
}

mkdir "$scratch/unpacked"
dpkg-deb -x "$sources/cbmc.deb" "$scratch/unpacked" || die "dpkg-deb could not unpack cbmc.deb"
[[ -f "$scratch/unpacked/usr/bin/cbmc" ]] || die "cbmc.deb holds no usr/bin/cbmc"
mv "$scratch/unpacked/usr" "$prefix/usr"
mkdir "$prefix/bin"
cbmc_wrapper >"$prefix/bin/cbmc"
chmod 0755 "$prefix/bin/cbmc"
