# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# How a gate ended, said by the runner that ran it (scripts/gate).
#
# A red gate says why before it ends, and the runner prints its FAILED line
# after that. Some ends leave the gate nothing to say: a signal (the kernel's
# out-of-memory killer, a clock, a stopped container) ends its shell before any
# line of its own runs, and an end its EXIT trap does see may come while a
# build writes only to its log. From 2026-12-20 five jobs of
# `cpp-thread-safe` and `cpp-thread-safe-suites` on main ended with the
# FAILED line right under their last progress line, and nothing in the log
# told an end by a signal from one by the gate's own shell; the runner knew the
# status and printed none of it. So the runner says, for every red gate, the
# status it ended with, the signal a status above 128 names, and, when the gate
# noted a build that had not ended (`_sce_gate_build_note` in
# scripts/gates/lib.sh), the last lines of that build's log. What the gate's
# own shell ended on is said by the gate library's EXIT trap
# (`_sce_gate_say_unchecked_end`), which alone can see it.
#
# Sourced by scripts/gate; written for bash 3.2, as the gate library is.

# The lines of a running build's log the report shows.
GATE_END_LOG_LINES=40

# gate_end_status <status>: the status in words, on stdout: "status 1", or,
# above 128 and within the signals, "status 137 (128 + 9: a process ended by
# signal 9, SIGKILL)".
gate_end_status() {
    local rc="$1" signal name=""
    if [[ "$rc" =~ ^[0-9]+$ ]] && (( rc > 128 && rc <= 128 + 64 )); then
        signal=$(( rc - 128 ))
        name="$(kill -l "$signal" 2>/dev/null)" || name=""
        printf 'status %s (128 + %s: a process ended by signal %s%s)\n' \
            "$rc" "$signal" "$signal" "${name:+, SIG${name#SIG}}"
    else
        printf 'status %s\n' "$rc"
    fi
}

# gate_end_report <slug> <status> <note file>: how the gate ended, on stdout:
# its status, and, when the note names the log of a build that had not ended,
# that log's last GATE_END_LOG_LINES lines. The note is emptied once it is
# read, so a runner around this one, which reads the same note when the gate
# ran in an image (`gate_in_container` in scripts/gate), does not show the
# log again.
gate_end_report() {
    local slug="$1" rc="$2" note="${3:-}" log=""
    printf 'gate: %s ended with %s\n' "$slug" "$(gate_end_status "$rc")"
    [[ -n "$note" && -s "$note" ]] || return 0
    IFS= read -r log <"$note" || true
    : >"$note" 2>/dev/null || true
    [[ -n "$log" ]] || return 0
    if [[ -f "$log" ]]; then
        printf 'gate: a build was running when %s ended; the last %s lines of its log, %s:\n' \
            "$slug" "$GATE_END_LOG_LINES" "$log"
        tail -n "$GATE_END_LOG_LINES" "$log"
    else
        printf 'gate: a build was running when %s ended, and its log, %s, is not on this machine\n' \
            "$slug" "$log"
    fi
    return 0
}
