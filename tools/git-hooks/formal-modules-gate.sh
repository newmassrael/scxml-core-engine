#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Refuse a push of a commit whose generated formal modules another semantics
# wrote (docs/adr/0115, D11, "Amended 2026-12-25"). Sourced by `pre-push`
# (`formal_modules_gate_commit`, over the tip of each ref the push publishes), so
# `bx --land` asks it as it pushes an item's ref, before the queue holds the item.
#
# A module `sce-codegen model` writes is written again when the semantics it
# extends changes, and that may change what a check says: a constant added to
# docs/formal/AppendixD.tla on 2026-12-25 changed Ref, Promise and Agrees of
# twelve modules. A check is changed by a commit of its own, with its reason
# (D11), and only the branch can make that commit. Left to the landing queue, the
# modules come in the one commit it derives, beside other files and with no
# reason, and the gate `formal-isolation` refuses it: item 1024, 33 minutes into its
# judgment.
#
# The unit is the tip and not the commit: a branch changes the semantics in one
# commit and brings the modules in the next, and both land together.
#
# Which modules another semantics wrote is answered by `formal_modules.py` beside
# this file, with git and a hash and no build. What it cannot see, a change of the
# generator that moves what a module says and not the semantics, the same
# amendment names.

# formal_modules_gate_commit <commit> <the ref it is pushed to>
formal_modules_gate_commit() {
    local commit="$1" ref="$2" here stale line
    here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    if ! stale="$(python3 -I "$here/formal_modules.py" "$commit")"; then
        printf '\nERROR formal-modules: which semantics wrote the formal modules of %s could not be\n' "${commit:0:12}" >&2
        printf 'read (above), so %s is not pushed. A commit from before\n' "$ref" >&2
        printf 'sce-build/crates/formal/src/formal/semantics.rs is rebased onto main first.\n' >&2
        return 1
    fi
    [[ -z "$stale" ]] && return 0
    printf '\nERROR formal-modules: %s at %s holds generated modules that\n' "$ref" "${commit:0:12}" >&2
    printf 'other semantics modules than its own wrote:\n' >&2
    while IFS= read -r line; do
        printf '  %s\n' "$line" >&2
    done <<<"$stale"
    printf 'The landing queue would write them again in the one commit it derives, and the gate\n' >&2
    printf 'formal-isolation refuses that commit where what a check says changes with them\n' >&2
    printf '(docs/adr/0115, D11), after the whole derive. The branch brings them:\n' >&2
    printf '  1. bx --action regen-trees\n' >&2
    printf '     writes them from the semantics of this tree.\n' >&2
    printf '  2. A commit of every module whose checks stay as they were: as a rule the ones named\n' >&2
    printf '     Flat, Assumptions, Timed and SelfComposed, and the document modules no holding run\n' >&2
    printf '     of docs/formal/models.json checks.\n' >&2
    printf '  3. A commit of the other modules, whose Ref, Promise or Agrees changes, and of\n' >&2
    printf '     nothing else but documents, with the reason in a bullet of its message:\n' >&2
    printf '       - Spec: <why>\n' >&2
    printf 'Where every module changes only the line that names its semantics, one commit holds\n' >&2
    printf 'them all. sce-codegen formal isolation <base>..<tip> judges the commits, as the gate does.\n' >&2
    return 1
}
