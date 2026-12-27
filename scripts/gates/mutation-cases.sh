#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: tree-hygiene.yml
#
# Every mutation casefile still applies to the tree it studies.
#
# `sce-build/tests/mutations/*.cases` is the only source in this repository
# that nothing compiles and nothing ran. Each case is written against a
# literal anchor in a file that goes on changing, and when the anchor moves
# or splits the case stops testing what its comment says it tests. The
# harness reports that honestly — to whoever runs it by hand, which between
# two commits is nobody.
#
# Measured, twice. `parallel_microstep_owns_exit_and_entry.cases` stood in
# the debt registry as CAUGHT 1/1 for a day while it was in fact
# INCONCLUSIVE, a commit having added an `else` next to its anchor; it
# surfaced only because someone went back to run it. And the first run of
# this gate found three more, in two files: an anchor that had come to match
# four places, so `edit()`'s "replace the first" was aiming at whichever
# backend appeared earliest in the file, and a pair whose anchor closed two
# `format!` calls where the cases were written to mean one each.
#
# What this gate asks is the half of a mutation round that costs nothing:
# does every case still find its anchor, is that anchor unambiguous, and
# does applying it still change the tree. It does not build and does not run
# a test, so it says "applies" and never "CAUGHT" — the verdict about
# whether a suite still turns red belongs to the full round,
# `scripts/mutate <casefile>`, which is a rebuild per case and stays a
# deliberate command.
#
# The trigger is the whole tree, and that is not laziness. What this gate
# reads is the union of every `mutation_targets` declaration inside the
# casefiles — sources under `sce/`, `sce-build/`, `backends/`, generator
# templates, a CMakeLists, two workflows and a gate script. A `paths:` list
# restating that union would be a second copy of a declaration the casefiles
# already carry, free to drift the moment a case names a new file. So this
# runs from tree-hygiene.yml, which declares no filter, for the same reason
# the gates already there do.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

CORPUS="sce-build/tests/mutations"

stale=()
cases=0
unchecked=0
CHECK_LOG="$(mktemp)"
sce_gate_on_exit "rm -f '$CHECK_LOG'"

# One casefile checked, its cases counted, and, when it no longer applies, its
# report printed with what checks each of its stale cases again. Both modes go
# through it, so a commit and the sweep say the same of the same casefile.
# `$2`, when given, names the staged files that brought the casefile here.
check_casefile() {
    local casefile="$1" quotes="${2:-}" output applied skipped
    if output="$(scripts/mutate --check "$casefile" 2>&1)"; then
        # `|| true` because grep exits 1 on no match, and a casefile that
        # reported success with no `applies` line is a condition for the
        # floor below to judge, not one for `set -e` to end the sweep on.
        applied="$(grep -c '^applies' <<<"$output" || true)"
        cases=$(( cases + applied ))
        # A ctest selector is only judged where the tree it names is
        # configured and current, and the harness says so when it is
        # neither. Said again here because this summary is what a reader
        # sees: a count of cases that "still apply" reads as a count of
        # cases that were checked, and on a machine with a stale build
        # tree those are two different numbers.
        skipped="$(grep -c 'selector NOT checked' <<<"$output" || true)"
        unchecked=$(( unchecked + skipped ))
        return 0
    fi
    stale+=("$casefile")
    printf '\n  FAIL: %s%s\n' "$casefile" "${quotes:+ (it quotes $quotes)}" >&2
    printf '%s\n' "$output" >&2
    # Each stale case, checked again alone (`scripts/mutate --check --case`).
    printf '%s\n' "$output" >"$CHECK_LOG"
    sce_gate_repro_from "$CHECK_LOG" -- scripts/mutate --check "$casefile"
}

# ── Staged-scope mode (tools/git-hooks/pre-commit) ────────────────
#
# The casefiles that quote a staged file, checked at the commit that moves it.
#
# Why it exists: an anchor goes stale in the commit that edits the file it
# quotes, and that commit is the one place where re-aiming it costs one line.
# The sweep below runs in CI after the push, and between the two nothing asked:
# measured 2026-12-09, two casefiles stood stale on main
# (a_kotlin_child_takes_a_handed_value_in_place_of_its_data.cases, after a
# commit added an argument to the call it quotes, and
# a_deployment_answers_from_a_file_of_its_own.cases, after a commit moved the
# block it quotes into a macro), and nothing refused either commit.
#
# Which casefiles quote a file is read from each casefile's own declaration,
# by the one parser of it, `scripts/mutate --declares`: a grep for the
# vocabulary is the second parser this repository has already had go stale
# (scripts/mutate says when). Each answer is kept under the repository's
# common git directory, keyed by the casefile's bytes and by the bytes of
# every file the harness is made of, so a commit declares only what changed
# since the last one asked, and the cost of a commit is the number of
# casefiles its files reach. The keeping never decides a verdict: an answer
# that is not there, for any reason, is declared again.
#
# A target a glob declares (`mutation_targets_glob`) depends on the tree as
# well as on those bytes, and the answer kept is the set the glob matched when
# it was read. That is enough for the question asked here. A case edits a file
# by naming it, so every file a case of the casefile edits was matched when its
# bytes last changed, or the casefile did not apply then; what a later commit
# can do to such a file is change or delete it, and either reaches the
# casefile through the answer kept. A file the glob comes to match later is
# one no case of those bytes edits, and adding it moves no anchor.
#
# What is checked is the working tree, as `scripts/mutate --check` reads it:
# a check of the index alone would need the whole index written out, since the
# check resolves the casefile's selector against the workspace. Where a file
# the judgment read has unstaged changes, the stage says which, so a refusal or
# a pass is read against the bytes it was made from. The sweep below, run by
# CI on every push, stays the gate of the whole corpus.
#
# No bypass of its own: `SKIP_PRECOMMIT=1` skips it with the hook's other
# stages.
if [[ "${1:-}" == "--staged" ]]; then
    mapfile -t staged < <(git diff --cached --name-only --no-renames --diff-filter=ACMRD)
    (( ${#staged[@]} )) || sce_gate_judged "nothing is staged, so no anchor moves"
    declare -A STAGED=()
    for path in "${staged[@]}"; do
        STAGED["$path"]=1
    done
    # The index's casefiles, so one added in this commit is among them, that
    # the working tree holds: the check reads them there.
    CASEFILES=()
    while IFS= read -r casefile; do
        [[ -f "$casefile" ]] && CASEFILES+=("$casefile")
    done < <(git ls-files "$CORPUS/*.cases")
    (( ${#CASEFILES[@]} )) || sce_gate_judged "the corpus holds no case, so no anchor can move"

    # The answers are kept under a key of the harness that gave them: the bytes
    # of every file it is made of, as it names them itself (`--harness`), so
    # an edit to anything it sources moves the key and no answer of the old
    # harness is read for the new one.
    if ! harness="$(scripts/mutate --harness 2>&1)"; then
        sce_gate_fail "scripts/mutate --harness could not name the files the harness is made of:
$harness"
    fi
    key="$(paste <(printf '%s\n' "$harness") \
                 <(printf '%s\n' "$harness" | git hash-object --stdin-paths) \
           | git hash-object --stdin)"
    common="$(git rev-parse --git-common-dir)"
    [[ "$common" == /* ]] || common="$SCE_REPO_ROOT/$common"
    KEPT="$common/sce-mutation-declares"
    CACHE="$KEPT/$key"

    # Only the current key is kept. Another worktree may be reading a directory
    # this removes, so each goes by a rename to a name no reader looks under,
    # which is atomic, and is deleted from there; a reader whose file went away
    # reads nothing and declares the casefile again, as it does for one it
    # never kept. A `.trash-` left by a run that stopped mid-delete goes too.
    for kept in "$KEPT"/* "$KEPT"/.trash-*; do
        [[ -e "$kept" && "$kept" != "$CACHE" ]] || continue
        if [[ "${kept##*/}" != .trash-* ]]; then
            trash="$KEPT/.trash-${kept##*/}-$$"
            mv "$kept" "$trash" 2>/dev/null || continue
            kept="$trash"
        fi
        rm -rf "$kept" 2>/dev/null || true
    done

    mapfile -t OIDS < <(printf '%s\n' "${CASEFILES[@]}" | git hash-object --stdin-paths)

    # A kept answer is read, never tested for first: the file can go between a
    # test and the read, and a read that finds nothing is a casefile declared
    # again. Nothing kept is ever needed for the verdict, only for its cost.
    declare -A TARGETS=()
    declare -A OID_OF=()
    to_declare=()
    for i in "${!CASEFILES[@]}"; do
        casefile="${CASEFILES[i]}"
        oid="${OIDS[i]}"
        OID_OF["$casefile"]="$oid"
        if kept_targets="$(cat "$CACHE/$oid.targets" 2>/dev/null)"; then
            TARGETS["$casefile"]="$kept_targets"
        else
            to_declare+=("$casefile")
        fi
    done

    if (( ${#to_declare[@]} )); then
        if (( ${#to_declare[@]} > 50 )); then
            sce_gate_step "reading the declarations of ${#to_declare[@]} casefile(s) once; later commits read them from $CACHE"
        fi
        declared_log="$(mktemp)"
        declared_err="$(mktemp)"
        sce_gate_on_exit "rm -f '$declared_log' '$declared_err'"
        if ! scripts/mutate --declares "${to_declare[@]}" >"$declared_log" 2>"$declared_err"; then
            sce_gate_fail "could not read the declarations of the casefiles; the last lines scripts/mutate printed:
$(tail -n 20 "$declared_err")
A casefile whose declaration cannot be read is one this stage cannot place."
        fi
        # One casefile prints its block bare; several introduce each with a
        # `casefile<TAB>path` line.
        current=""
        (( ${#to_declare[@]} == 1 )) && current="${to_declare[0]}"
        declare -A FRESH=()
        while IFS=$'\t' read -r key value; do
            case "$key" in
                casefile) current="$value" ;;
                target) FRESH["$current"]+="$value"$'\n' ;;
                # A file its regeneration names (`mutation_regen`), marked, since no
                # case edits it: deleting it is what breaks the casefile.
                regen) FRESH["$current"]+="regen"$'\t'"$value"$'\n' ;;
            esac
        done <"$declared_log"
        # Kept where the directory can be made and written; where it cannot
        # (removed by another worktree's run a moment ago, or not writable),
        # the answers serve this run alone.
        keep=0
        mkdir -p "$CACHE" 2>/dev/null && keep=1
        for casefile in "${to_declare[@]}"; do
            targets="${FRESH[$casefile]:-}"
            TARGETS["$casefile"]="$targets"
            (( keep )) || continue
            oid="${OID_OF[$casefile]}"
            { printf '%s' "$targets" >"$CACHE/$oid.targets.$$" \
                && mv -f "$CACHE/$oid.targets.$$" "$CACHE/$oid.targets"; } 2>/dev/null \
                || rm -f "$CACHE/$oid.targets.$$" 2>/dev/null || true
        done
    fi

    selected=()
    declare -A REACHED_BY=()
    for casefile in "${CASEFILES[@]}"; do
        reached=""
        [[ -n "${STAGED[$casefile]:-}" ]] && reached="$casefile"
        while IFS= read -r target; do
            if [[ "$target" == regen$'\t'* ]]; then
                target="${target#*$'\t'}"
                # Its bytes are the round's to judge; that it is there is asked here.
                [[ ! -e "$target" ]] || continue
            fi
            [[ -n "$target" && -n "${STAGED[$target]:-}" ]] || continue
            reached+="${reached:+ }$target"
        done <<<"${TARGETS[$casefile]:-}"
        if [[ -n "$reached" ]]; then
            selected+=("$casefile")
            REACHED_BY["$casefile"]="$reached"
        fi
    done
    (( ${#selected[@]} )) || sce_gate_judged "no staged file is one a mutation case quotes"

    # The bytes the check reads, where they are not the bytes being committed.
    mapfile -t unstaged < <(git diff --name-only --no-renames)
    differ=()
    for path in ${unstaged[@]+"${unstaged[@]}"}; do
        for casefile in "${selected[@]}"; do
            if [[ "$path" == "$casefile" || " ${REACHED_BY[$casefile]} " == *" $path "* ]]; then
                differ+=("$path")
                break
            fi
        done
    done
    if (( ${#differ[@]} )); then
        sce_gate_step "read from the working tree, which differs from the index at: ${differ[*]}"
    fi

    # A target the checkout does not hold, and this commit does not delete, is
    # a file of a generated tree (`<tree>:<path>`): `--check` materializes
    # the tree with sce-codegen, and builds the generator first when the one
    # under target/ was built from other sources. A commit builds nothing, so
    # such a casefile is checked where the generator is current and is
    # otherwise named as left to the sweep, whose job builds it.
    generator=""
    reads_a_tree() {
        local target
        while IFS= read -r target; do
            [[ -n "$target" && "$target" != regen$'\t'* ]] || continue
            [[ -e "$target" || -n "${STAGED[$target]:-}" ]] || return 0
        done <<<"${TARGETS[$1]:-}"
        return 1
    }
    generator_is_current() {
        if [[ -z "$generator" ]]; then
            # shellcheck source=scripts/lib/sce_codegen.sh
            source scripts/lib/sce_codegen.sh
            generator=no
            sce_codegen_current "$SCE_REPO_ROOT" >/dev/null && generator=yes
        fi
        [[ "$generator" == yes ]]
    }
    left=()
    for casefile in "${selected[@]}"; do
        if reads_a_tree "$casefile" && ! generator_is_current; then
            left+=("$casefile")
            continue
        fi
        check_casefile "$casefile" "${REACHED_BY[$casefile]}"
    done
    if (( ${#stale[@]} )); then
        sce_gate_fail "${#stale[@]} casefile(s) that quote a staged file no longer apply: ${stale[*]}
Re-aim each anchor named above at the site its case comment describes, in
this commit. A case whose meaning is gone is reported, not deleted."
    fi
    if (( ${#left[@]} )); then
        sce_gate_step "NOT checked at the commit, as sce-codegen is not built from these sources to materialize the tree they read: ${left[*]} (the sweep in CI checks them; locally: scripts/mutate --check <casefile>)"
    fi
    sce_gate_judged "$(( ${#selected[@]} - ${#left[@]} )) casefile(s) that quote a staged file still apply: $cases case(s)"
fi

# Lower bounds on the sweep, not on the corpus. They fail when the
# enumeration stops finding the tree — the failure mode that makes a gate
# report green for having examined nothing. Both sit well under today's
# reading (22 files, 124 cases) so that deleting a case is an ordinary edit
# and losing the directory is not.
MIN_CASEFILES=20
MIN_CASES=100

mapfile -t CASEFILES < <(git ls-files "$CORPUS/*.cases")
if (( ${#CASEFILES[@]} < MIN_CASEFILES )); then
    sce_gate_fail "found ${#CASEFILES[@]} casefile(s) under $CORPUS, expected at least $MIN_CASEFILES — the sweep is not reaching the corpus"
fi

for casefile in "${CASEFILES[@]}"; do
    check_casefile "$casefile"
done

if (( ${#stale[@]} > 0 )); then
    sce_gate_fail "${#stale[@]} casefile(s) no longer apply to the tree: ${stale[*]}
Each one is a mutation that reads as evidence and produces none. Re-aim the
anchor at the site the case comment describes — widening it with a line of
surrounding context is what makes an ambiguous one say which site it means."
fi

# After the failure check, so a corpus that is failing gets the reason that
# explains it rather than a count that follows from it.
if (( cases < MIN_CASES )); then
    sce_gate_fail "only $cases case(s) checked across ${#CASEFILES[@]} casefile(s), expected at least $MIN_CASES — the harness is reporting fewer cases than the corpus holds"
fi

if (( unchecked > 0 )); then
    sce_gate_step "$cases case(s) in ${#CASEFILES[@]} casefile(s) still apply — \
$unchecked selector(s) not checked (their ctest tree is absent or not current)"
else
    sce_gate_step "$cases case(s) in ${#CASEFILES[@]} casefile(s) still apply"
fi
