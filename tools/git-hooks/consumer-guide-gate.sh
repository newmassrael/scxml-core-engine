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
# `chore` commit that regenerates its goldens, and the guide section belongs to the
# `feat`. Judged commit by commit, the `chore` would be refused for a section its
# landing already has.
#
# What is consumer-visible is answered by `consumer_visible_change.py` beside this
# file. A range it names a path for must also change
# `docs/SCE_CODEC_CONSUMER_MIGRATION.md`, or carry, in one of its commit messages,
# a bullet that starts `- No consumer-visible change:` and says why. The bullet is
# the author's claim and the reviewer's to check; the gate only makes it written.

CONSUMER_GUIDE="docs/SCE_CODEC_CONSUMER_MIGRATION.md"
CONSUMER_GUIDE_WAIVER='^- No consumer-visible change: .+'

# consumer_guide_gate_range <base>..<head>
consumer_guide_gate_range() {
    local range="$1" here visible path messages
    here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    if ! visible="$(python3 "$here/consumer_visible_change.py" "$range")"; then
        printf '\nERROR consumer-guide: could not read the range %s\n' "$range" >&2
        return 1
    fi
    [[ -z "$visible" ]] && return 0
    if [[ -n "$(git diff --name-only "$range" -- "$CONSUMER_GUIDE")" ]]; then
        return 0
    fi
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
    printf 'compiles against, or what a decode refuses, and %s\n' "$CONSUMER_GUIDE" >&2
    printf 'has no section for it (docs/adr/0078 §2):\n' >&2
    while IFS= read -r path; do
        printf '  %s\n' "$path" >&2
    done <<<"$visible"
    printf 'Add the section (commits, what breaks, how to write it now), or, if nothing\n' >&2
    printf 'a consumer uses changed, say so in a commit message with a bullet\n' >&2
    printf '  - No consumer-visible change: <why>\n' >&2
    return 1
}

# consumer_guide_gate_commit <message file>
#
# The same judgement at the commit, so an author meets it where the change is
# made and not hours later at the push (2026-12-16: a one-line fix waited for a
# second check of its whole workspace because the push found it). The unit is
# still the landing: the staged change passes where it stages the guide, where
# its message carries the bullet, or where a commit of this branch since main
# already did either (a `chore` regenerating the goldens of a `feat` that wrote
# the section).
consumer_guide_gate_commit() {
    local msg="$1" here visible base messages
    here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    if ! visible="$(python3 "$here/consumer_visible_change.py" --staged)"; then
        printf '\nERROR consumer-guide: could not read the staged change\n' >&2
        return 1
    fi
    [[ -z "$visible" ]] && return 0
    if [[ -n "$(git diff --cached --name-only -- "$CONSUMER_GUIDE")" ]]; then
        return 0
    fi
    if grep -Eq "$CONSUMER_GUIDE_WAIVER" "$msg"; then
        return 0
    fi
    if base="$(git merge-base HEAD origin/main 2>/dev/null)" && [[ -n "$base" ]]; then
        if [[ -n "$(git diff --name-only "$base..HEAD" -- "$CONSUMER_GUIDE")" ]]; then
            return 0
        fi
        messages="$(git log --format=%B "$base..HEAD")"
        if grep -Eq "$CONSUMER_GUIDE_WAIVER" <<<"$messages"; then
            return 0
        fi
    fi
    printf '\nERROR consumer-guide: this commit changes what a downstream consumer\n' >&2
    printf 'compiles against, or what a decode refuses, and %s\n' "$CONSUMER_GUIDE" >&2
    printf 'has no section for it (docs/adr/0078 §2):\n' >&2
    while IFS= read -r path; do
        printf '  %s\n' "$path" >&2
    done <<<"$visible"
    printf 'Stage the section (commits, what breaks, how to write it now), or, if\n' >&2
    printf 'nothing a consumer uses changed, add to this message the bullet\n' >&2
    printf '  - No consumer-visible change: <why>\n' >&2
    return 1
}
