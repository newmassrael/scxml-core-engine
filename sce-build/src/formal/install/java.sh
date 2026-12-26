#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Put the pinned JDK together: Eclipse Temurin's for Linux on x64, whose archive
# unpacks as `jdk-<version>/`. TLC and Apalache run on its `bin/java`, and TLC's
# build compiles by its `javac`. Its own `bin/java` answers `--version`.
#
#     java.sh <version> <sources> <prefix> <scratch>
#
# Of <sources> it reads `jdk.tar.gz`. What the words are and who gives them is
# in ../install_tool.sh, "A TOOL'S PROCEDURE".
set -euo pipefail

if [[ $# -ne 4 ]]; then
    echo "usage: java.sh <version> <sources> <prefix> <scratch>" >&2
    exit 2
fi
version="$1"
sources="$2"
prefix="$3"
scratch="$4"

die() {
    echo "install/java.sh: $*" >&2
    exit 1
}

mkdir "$scratch/unpacked"
tar -xzf "$sources/jdk.tar.gz" -C "$scratch/unpacked" || die "tar could not unpack jdk.tar.gz"
built="$scratch/unpacked/jdk-$version"
[[ -f "$built/bin/java" ]] || die "jdk.tar.gz holds no jdk-$version/bin/java"
mv -T "$built" "$prefix"
