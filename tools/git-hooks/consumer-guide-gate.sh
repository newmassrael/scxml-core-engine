#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Refuse a push whose commits change what a downstream consumer compiles against,
# or what a decode refuses, without saying how to follow it (docs/adr/0078 §2).
# Sourced by `pre-push` (`consumer_guide_gate_range`, over the commits the push
# publishes).
#
# The unit is the push, not the commit: a landing here is a `feat` commit and the
# `chore` commit that regenerates its goldens, and the migration entry belongs to
# the `feat`. Judged commit by commit, the `chore` would be refused for an entry
# its landing already has.
#
# What is consumer-visible is answered by `consumer_visible_change.py` beside this
# file. A range it names a path for must also add an entry to `docs/migration/`,
# or carry, in one of its commit messages, a bullet that starts
# `- No consumer-visible change:` and says why. The bullet is the author's claim
# and the reviewer's to check; the gate only makes it written.
#
# Which entries a change adds, and that the record they are of is kept as it is
# read, is answered by `migration_entry.py` beside this file, whatever else the
# change holds. It says itself what it refuses.

CONSUMER_GUIDE_WAIVER='^- No consumer-visible change: .+'

# consumer_guide_gate_range <base>..<head>
consumer_guide_gate_range() {
    local range="$1" here entries visible path messages
    here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    entries="$(python3 "$here/migration_entry.py" "$range")" || return 1
    if ! visible="$(python3 "$here/consumer_visible_change.py" "$range")"; then
        printf '\nERROR consumer-guide: could not read the range %s\n' "$range" >&2
        return 1
    fi
    [[ -z "$visible" ]] && return 0
    [[ -n "$entries" ]] && return 0
    if ! messages="$(git log --format=%B "$range")"; then
        printf '\nERROR consumer-guide: could not read the messages of %s\n' "$range" >&2
        return 1
    fi
    # A HERESTRING, never `git log | grep -q`. `grep -q` leaves at its first
    # match, `git log` flushes each commit into a pipe and takes SIGPIPE on the
    # next one, and pre-push's `pipefail` reads that as no waiver. MEASURED:
    # under load, 420 of 2880 runs refused a range whose newest commit waived;
    # read from the herestring, none did.
    if grep -Eq "$CONSUMER_GUIDE_WAIVER" <<<"$messages"; then
        return 0
    fi
    printf '\nERROR consumer-guide: these commits change what a downstream consumer\n' >&2
    printf 'compiles against, or what a decode refuses, and add no entry to\n' >&2
    printf 'docs/migration/ for it (docs/adr/0078 §2):\n' >&2
    while IFS= read -r path; do
        printf '  %s\n' "$path" >&2
    done <<<"$visible"
    printf 'Add the entry (docs/migration/README.md), or, if nothing a consumer uses\n' >&2
    printf 'changed, say so in a commit message with a bullet\n' >&2
    printf '  - No consumer-visible change: <why>\n' >&2
    return 1
}

# consumer_guide_gate_commit <message file>
#
# The same judgement at the commit, so an author meets it where the change is
# made and not hours later at the push (2026-12-16: a one-line fix waited for a
# second check of its whole workspace because the push found it). The unit is
# still the landing: the staged change passes where it or a commit of this branch
# since main adds an entry, and where its message or one of theirs carries the
# bullet (a `chore` regenerating the goldens of a `feat` that wrote the entry).
consumer_guide_gate_commit() {
    local msg="$1" here entries visible path base messages
    here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    entries="$(python3 "$here/migration_entry.py" --staged)" || return 1
    if ! visible="$(python3 "$here/consumer_visible_change.py" --staged)"; then
        printf '\nERROR consumer-guide: could not read the staged change\n' >&2
        return 1
    fi
    [[ -z "$visible" ]] && return 0
    [[ -n "$entries" ]] && return 0
    if grep -Eq "$CONSUMER_GUIDE_WAIVER" "$msg"; then
        return 0
    fi
    if base="$(git merge-base HEAD origin/main 2>/dev/null)" && [[ -n "$base" ]]; then
        messages="$(git log --format=%B "$base..HEAD")"
        if grep -Eq "$CONSUMER_GUIDE_WAIVER" <<<"$messages"; then
            return 0
        fi
    fi
    printf '\nERROR consumer-guide: this commit changes what a downstream consumer\n' >&2
    printf 'compiles against, or what a decode refuses, and neither it nor a commit\n' >&2
    printf 'of its branch adds an entry to docs/migration/ for it (docs/adr/0078 §2):\n' >&2
    while IFS= read -r path; do
        printf '  %s\n' "$path" >&2
    done <<<"$visible"
    printf 'Stage the entry (docs/migration/README.md), or, if nothing a consumer uses\n' >&2
    printf 'changed, add to this message the bullet\n' >&2
    printf '  - No consumer-visible change: <why>\n' >&2
    return 1
}
