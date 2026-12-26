#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Unpack the source of one commit, once its archive is held to that commit.
#
#     source_of_commit.sh <archive> <commit> <into>
#
# <archive> is GitHub's archive of a commit, which `git archive` made: a gzipped
# tar of one directory, whose header records the commit. It is held to <commit>,
# the full hash the pins name, as well as to the digest it was admitted by, so a
# pin whose commit and whose digest name two sources is refused and not built.
# What the one directory holds is unpacked into <into>, which it makes.
#
# TLC and TLAPS are built from such sources, so their procedures (tlc.sh,
# tlaps.sh) both run this. So a change of it builds both again on every build
# machine, TLAPS for tens of minutes, and a landing that carries one is prepared
# before it is submitted (`bx --prepare-tools --at <commit>`).
set -euo pipefail

if [[ $# -ne 3 ]]; then
    echo "usage: source_of_commit.sh <archive> <commit> <into>" >&2
    exit 2
fi
archive="$1"
commit="$2"
into="$3"
name="$(basename "$archive")"

die() {
    echo "install/source_of_commit.sh: $*" >&2
    exit 1
}

[[ "$commit" =~ ^[0-9a-f]{40}$ ]] ||
    die "$name is to be held to '$commit', which is no commit of 40 lowercase hex digits"
mkdir "$into"
# Decompressed whole and then read: git reads the header alone and ends, and a
# pipe it no longer reads would end gzip with a signal.
gzip -dc "$archive" >"$into.tar" || die "gzip could not read $name"
recorded="$(git get-tar-commit-id <"$into.tar" || true)"
[[ "$recorded" == "$commit" ]] ||
    die "$name holds the source of commit ${recorded:-none recorded}, and its pin names $commit"
tar -xf "$into.tar" -C "$into" --strip-components=1 || die "tar could not unpack $name"
rm -f "$into.tar"
