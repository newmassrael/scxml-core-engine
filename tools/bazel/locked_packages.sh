#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The packages of crates.io a Cargo.lock holds, one per line: its name, its version
# and the sha256 of its archive, in the order of the lock.
#
#     locked_packages.sh <Cargo.lock>
#
# Read by the repository rule that fetches each archive (sce_seam_packages in
# seam_tools.bzl, docs/adr/0238, order step 3), since Starlark reads no TOML and a
# repository rule has no target of its own build, the generator among them, to ask.
# It is no reader of TOML: a lock is written by cargo alone, each field of a
# package on a line of its own. The test
# sce-build/tests/the_seam_tools_repository_is_made_by_the_one_installer.rs holds
# what it reads of this repository's lock to a reader of TOML's.
#
# A package of the tree has no source, and one of another registry or of Git's has no
# archive of crates.io; each is left out, and the judge that needs one refuses it by
# name.
set -euo pipefail

if [[ $# -ne 1 || ! -f "$1" ]]; then
    echo "usage: locked_packages.sh <Cargo.lock>" >&2
    exit 2
fi

awk '
    function given(line) {
        sub(/^[a-z]+ = "/, "", line)
        sub(/"$/, "", line)
        return line
    }
    function said() {
        if (source == "registry+https://github.com/rust-lang/crates.io-index") {
            if (name == "" || version == "" || checksum == "") {
                printf "locked_packages: %s %s of crates.io has no checksum\n", name, version >"/dev/stderr"
                failed = 1
            }
            print name, version, checksum
        }
        name = version = source = checksum = ""
    }
    /^\[/ { said(); inside = ($0 == "[[package]]"); next }
    !inside { next }
    /^name = "/ { name = given($0) }
    /^version = "/ { version = given($0) }
    /^source = "/ { source = given($0) }
    /^checksum = "/ { checksum = given($0) }
    END { said(); exit failed }
' "$1"
