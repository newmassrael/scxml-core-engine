#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# What the pre-push hook hands the gates: which selection the push asks for, and
# where the gates run. Sourced by `pre-push`, and by `test-prepush-gates.sh`,
# which drives both functions with a stand-in bx and a stand-in runner.
#
# ## Whether the push is a landing: an update to main is the queue's judgment
#
# main moves only through the bx landing queue (bx RFC 0024): a GitHub ruleset
# lets the queue's integrator alone update `refs/heads/main`, and the integrator
# judges each candidate by running this hook for the landing push's own line,
# `refs/heads/main <candidate> refs/heads/main <base>`. Such a push says so
# (`--landing`): it selects what any push selects, the gates that fit
# `PUSH_BUDGET_S`, and every unit counts no skip as a pass. The `ci_only` gates
# it reaches are audited by hosted CI after landing, and named. That is the
# owner's decision of 2026-11-25, which replaced a judgment of every reached
# gate (`ci_only` included, from 2026-11-08) that took about 1.5 h on the
# fleet: before landing only fast, deterministic gates, no automatic revert,
# and a red found after landing repaid by a follow-up commit (ADR 0120,
# amendment of 2026-11-25). The refs of the queue itself keep
# bx-land-refs.sh's rules (a genuine item runs none of the gates this file hands
# on; submission_gates.py asks it the few cheap ones that read text alone).
#
# The flag is all this file decides. WHICH gates are selected is the
# registry's (`select` in gate_registry.py), so the hook, the runner and the
# plan cannot select differently.
#
# ## Where: bx when `$BX` names it, else the runner in place
#
# Through bx the push is the set of checks `prepush` (bx.toml), planned by the
# runner from the same selection arguments an in-place run takes.
#
# bx runs that plan with an environment of its own, so a variable set here that
# names what some gate judges (`SCE_FLEET_CACHE`; "A gate with nothing to
# judge" in gate_registry.py) would be unknown to it, and the plan would leave
# the gate out. The hook says such a name in the plan's words, `--given NAME`,
# never its value, which bx reads itself and gives the unit. In place the runner
# reads this environment. A table that cannot be asked is no push that was given
# nothing: the push stops there, with 2, not measured.
#
# ## A line the landing queue judged is not judged again
#
# The integrator judges a candidate by running this hook for the landing push's
# own line, and then makes that push, which runs this hook once more. For that
# second run it names the lines its judgment passed in the file
# `$BX_LAND_PRE_PUSH_VERDICT` (bx RFC 0024, 3.6 and 4.6a): a first line
# `bx-land-pre-push-verdict 1`, then git's four words a line. A pushed line
# whose local sha, remote ref and remote sha are those of a line of that file is
# the commit this hook passed over that value of the target, so its gates are
# not run a second time. The first word is a name the pushing side chose and is
# not compared. A target that moved has another remote sha, matches no line, and
# is judged as any push is.
#
# Measured 2026-12-08, before this: one item's judgment took 303 s and its push
# 1064 s, since no unit of the judgment was kept for the push to read (four are
# keyed by the whole tree, one reads the network) and each was measured again.
#
# What stays: the checks of what a push PUBLISHES (terms, identities, the
# consumer guide) walk every pushed line as before, since they cost seconds.
# `PREPUSH_FULL=1` asks for every gate and gets it, whatever the file names. A
# file that cannot be read, or begins with another first line, names nothing:
# every line is judged, and the hook says why. The variable is no secret and
# needs none: like `SKIP_PREPUSH` it is a way past the gates for whoever sets
# it, and the remote lets the integrator alone move main.
#
# ## The status is handed through unchanged
#
# The integrator reads the hook's exit status: 0 lands the item, 1 is a gate
# that found the tree wrong, and anything else is judged again and then sent
# back as not measured. bx ends with 2 when a unit was not measured (a machine
# could not run it, or it never finished), and the runner's own 3 is a gate
# that could not run. Mapping either to 0 would land an item nobody judged, so
# `run_gates` adds no fallback, swallows nothing and pipes nothing: its status
# is bx's or the runner's.

# prepush_select_refs  (the gated refs on stdin, git's four words a line)
#   -> sets PREPUSH_SELECT_ARGS: (--landing) when one of the refs updates
#      refs/heads/main with a commit, else empty.
#
# The REMOTE ref decides, since that is what the push moves; a deletion moves
# main to nothing and publishes no commit for a gate to judge.
prepush_select_refs() {
    local _lref lsha rref _rsha
    PREPUSH_SELECT_ARGS=()
    while read -r _lref lsha rref _rsha; do
        [[ -z "${lsha:-}" ]] && continue
        [[ "$lsha" =~ ^0+$ ]] && continue
        if [[ "$rref" == "refs/heads/main" ]]; then
            PREPUSH_SELECT_ARGS=(--landing)
            return 0
        fi
    done
    return 0
}

PREPUSH_VERDICT_FORMAT="bx-land-pre-push-verdict 1"

# What says which variables name something a gate judges, beside this file.
PREPUSH_GATE_TABLE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/gate_table.py"

# prepush_drop_judged_refs  (the gated refs on stdin, git's four words a line)
#   -> sets PREPUSH_UNJUDGED_REFS, the lines the gates still walk, and
#      PREPUSH_JUDGED_REFS, the lines `$BX_LAND_PRE_PUSH_VERDICT` names; says one
#      line on stderr for each line it drops, and one when the file names none.
prepush_drop_judged_refs() {
    local entry="" lref="" lsha="" rref="" rsha="" text="" judged="" line=""
    PREPUSH_UNJUDGED_REFS=""
    PREPUSH_JUDGED_REFS=""
    if [[ -n "${BX_LAND_PRE_PUSH_VERDICT:-}" ]]; then
        if ! text="$(cat -- "$BX_LAND_PRE_PUSH_VERDICT" 2>/dev/null)"; then
            printf 'pre-push: the landing verdict %s cannot be read; every line is judged\n' \
                "$BX_LAND_PRE_PUSH_VERDICT" >&2
        elif [[ "${text%%$'\n'*}" != "$PREPUSH_VERDICT_FORMAT" ]]; then
            printf 'pre-push: the landing verdict begins "%s", not "%s"; every line is judged\n' \
                "${text%%$'\n'*}" "$PREPUSH_VERDICT_FORMAT" >&2
        elif [[ "$text" == *$'\n'* ]]; then
            # The words after the first, a line each: what a pushed line is compared with.
            while IFS= read -r line || [[ -n "$line" ]]; do
                read -r lref lsha rref rsha <<<"$line" || true
                line=""
                [[ -n "${rsha:-}" ]] && judged+="$lsha $rref $rsha"$'\n'
            done <<<"${text#*$'\n'}"
        fi
    fi
    # A last line with no newline is a line too (`read` fails on it, having read it).
    while IFS= read -r entry || [[ -n "$entry" ]]; do
        lref="" lsha="" rref="" rsha=""
        read -r lref lsha rref rsha <<<"$entry" || true
        entry=""
        [[ -n "${lsha:-}" ]] || continue
        if [[ -n "$judged" ]] && grep -qxF -- "$lsha $rref $rsha" <<<"$judged"; then
            PREPUSH_JUDGED_REFS+="$lref $lsha $rref $rsha"$'\n'
            printf 'pre-push: %s at %s over %s is a line the landing queue judged; its gates are not run again\n' \
                "$rref" "${lsha:0:12}" "${rsha:0:12}" >&2
            continue
        fi
        PREPUSH_UNJUDGED_REFS+="$lref $lsha $rref $rsha"$'\n'
    done
    return 0
}

# run_gates <runner arguments...>  -> the status of bx, or of the runner, as is.
#
# `RUNNER` is the hook's path to scripts/gate, used when `$BX` does not name an
# executable bx. The bx line is the one `gate_registry_contract` reads.
run_gates() {
    local names="" name=""
    local -a given=()
    if [[ -n "${BX:-}" && -x "${BX}" ]]; then
        if ! names="$(python3 -I "$PREPUSH_GATE_TABLE" given)"; then
            printf 'pre-push: %s could not say what this environment gives the gates to judge (above)\n' \
                "$PREPUSH_GATE_TABLE" >&2
            return 2
        fi
        while IFS= read -r name; do
            [[ -n "$name" ]] && given+=(--given "$name")
        done <<<"$names"
        "$BX" --checks prepush -- bash scripts/gate --plan "$@" ${given[@]+"${given[@]}"}
    else
        "${RUNNER:?run_gates needs RUNNER, the path of scripts/gate}" "$@"
    fi
}
