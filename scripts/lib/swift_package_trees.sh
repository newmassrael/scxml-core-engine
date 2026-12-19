#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The declared trees a SwiftPM package of this repository compiles and no build of it writes
# (docs/adr/0097, the amendment on the Mesh libraries): the uncommitted trees rooted in the
# package or in a package it depends on by path, which `sce-codegen materialize` writes into the
# checkout before the package is built, as a consumer of a commit does. A package whose manifest
# applies the build tool plugin `MaterializeTree` writes its own trees at the start of every
# build, so none rooted in it is named; the packages it depends on are still followed.
#
# Read from the manifests and the tree declarations (`tools/codegen/trees/*.toml`), so a new
# dependency or a new tree is followed with nothing written down here: every caller that builds a
# Swift package, the Swift lane (scripts/test_swift_backend.sh) and a mutation round's Swift
# runner (scripts/mutate) alike, asks this one function.
#
#   sce_swift_package_trees <checkout> <package directory, relative to the checkout>
#
# Prints the name of each such tree, one per line, each once.

sce_swift_package_trees() {
    local checkout package
    checkout="$(cd "$1" && pwd -P)" || return 1
    package="$(cd "$checkout/$2" && pwd -P)" || return 1
    local -A seen=() named=()
    local -a pending=("$package")
    local dir manifest dep path tree roots name
    while [[ ${#pending[@]} -gt 0 ]]; do
        dir="${pending[0]}"
        pending=("${pending[@]:1}")
        [[ -z "${seen[$dir]+set}" ]] || continue
        seen[$dir]=1
        manifest="$dir/Package.swift"
        if [[ ! -f "$manifest" ]]; then
            printf 'sce_swift_package_trees: %s holds no Package.swift\n' "$dir" >&2
            return 1
        fi
        while IFS= read -r dep; do
            if ! path="$(cd "$dir/$dep" && pwd -P)"; then
                printf 'sce_swift_package_trees: %s depends on %s, which is no directory\n' \
                    "$manifest" "$dep" >&2
                return 1
            fi
            pending+=("$path")
        done < <(sed -nE 's/.*\.package\(path: *"([^"]+)".*/\1/p' "$manifest")
        grep -qF 'MaterializeTree' "$manifest" && continue
        for tree in "$checkout"/tools/codegen/trees/*.toml; do
            grep -qE '^committed *= *false' "$tree" || continue
            roots="$(sed -nE '/^roots *=/,/\]/p' "$tree")"
            grep -qF "\"${dir#"$checkout"/}/" <<<"$roots" || continue
            name="$(sed -nE 's/^name *= *"([^"]+)".*/\1/p' "$tree")"
            name="${name%%$'\n'*}"
            [[ -n "$name" && -z "${named[$name]+set}" ]] || continue
            named[$name]=1
            printf '%s\n' "$name"
        done
    done
}
