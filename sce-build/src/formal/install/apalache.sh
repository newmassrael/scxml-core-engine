#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Put the pinned Apalache together: the release's archive, which unpacks as
# `apalache-<version>/`; its standard modules Apalache and Variants, taken out of
# its jar into `modules/`, where TLC reads them for a model that extends them; and
# the program `bin/apalache`.
#
#     apalache.sh <version> <sources> <prefix> <scratch>
#
# Of <sources> it reads `apalache.tgz`. What the words are and who gives them is
# in ../install_tool.sh, "A TOOL'S PROCEDURE". It needs unzip.
set -euo pipefail

if [[ $# -ne 4 ]]; then
    echo "usage: apalache.sh <version> <sources> <prefix> <scratch>" >&2
    exit 2
fi
version="$1"
sources="$2"
prefix="$3"
scratch="$4"

die() {
    echo "install/apalache.sh: $*" >&2
    exit 1
}

# The program `bin/apalache`: the release's own launcher, `bin/apalache-mc`,
# which sets the JVM's heap and collector as its authors run it. It answers
# `--version` by itself, so a check of an installation starts no JVM.
apalache_wrapper() {
    cat <<EOF
#!/bin/sh
# Written by sce-build/src/formal/install/apalache.sh: Apalache $version, run by its own launcher.
if [ "\$1" = --version ]; then
    echo "apalache $version"
    exit 0
fi
exec "\$(dirname "\$(readlink -f "\$0")")/apalache-mc" "\$@"
EOF
}

mkdir "$scratch/unpacked"
tar -xzf "$sources/apalache.tgz" -C "$scratch/unpacked" || die "tar could not unpack apalache.tgz"
built="$scratch/unpacked/apalache-$version"
for needed in bin/apalache-mc lib/apalache.jar; do
    [[ -f "$built/$needed" ]] || die "apalache.tgz holds no apalache-$version/$needed"
done
mkdir -p "$built/modules"
for name in Apalache Variants; do
    module="tla2sany/StandardModules/$name.tla"
    unzip -q -j -o "$built/lib/apalache.jar" "$module" -d "$built/modules" ||
        die "the lib/apalache.jar of apalache.tgz holds no $module"
    [[ -f "$built/modules/$name.tla" ]] || die "the lib/apalache.jar of apalache.tgz holds no $module"
done
apalache_wrapper >"$built/bin/apalache"
chmod 0755 "$built/bin/apalache"
mv -T "$built" "$prefix"
