#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Put the pinned Storm together: the release's Debian package, unpacked and never
# installed. Its `usr/` is kept, and the program `bin/storm` runs what it holds;
# what the package asks of the system it does not get by being unpacked.
#
#     storm.sh <version> <sources> <prefix> <scratch>
#
# Of <sources> it reads `storm.deb`. What the words are and who gives them is in
# ../install_tool.sh, "A TOOL'S PROCEDURE". It needs dpkg-deb.
set -euo pipefail

if [[ $# -ne 4 ]]; then
    echo "usage: storm.sh <version> <sources> <prefix> <scratch>" >&2
    exit 2
fi
version="$1"
sources="$2"
prefix="$3"
scratch="$4"

die() {
    echo "install/storm.sh: $*" >&2
    exit 1
}

# The program `bin/storm`: the package's program run with the libraries the
# package holds, which it does not find by itself (its run path names
# /usr/local/lib, where it is not unpacked). The libraries it asks of the
# system are found where the system keeps them. It answers `--version` by itself.
storm_wrapper() {
    cat <<EOF
#!/bin/sh
# Written by sce-build/src/formal/install/storm.sh: Storm $version, run with the libraries of its package.
if [ "\$1" = --version ]; then
    echo "storm $version"
    exit 0
fi
here="\$(dirname "\$(readlink -f "\$0")")/.."
LD_LIBRARY_PATH="\$here/usr/lib" exec "\$here/usr/bin/storm-$version" "\$@"
EOF
}

mkdir "$scratch/unpacked"
dpkg-deb -x "$sources/storm.deb" "$scratch/unpacked" || die "dpkg-deb could not unpack storm.deb"
[[ -f "$scratch/unpacked/usr/bin/storm-$version" ]] ||
    die "storm.deb holds no usr/bin/storm-$version"
mv "$scratch/unpacked/usr" "$prefix/usr"
mkdir "$prefix/bin"
storm_wrapper >"$prefix/bin/storm"
chmod 0755 "$prefix/bin/storm"
