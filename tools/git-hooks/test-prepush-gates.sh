#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# What the pre-push hook hands the gates (prepush-gates.sh), on a repository made here, with a stand-in
# bx and a stand-in runner that record what they were asked and end with a status the case chooses.
#
# The selection:
#   1. an update to refs/heads/main says it is a landing (--landing)
#   2. a push of another branch does not
#   3. a deletion of main publishes nothing and does not
#   4. a branch whose name only starts with main does not
#   5. a push of a branch and main together does
#
# The whole hook, run as git runs it, so the wiring is what is tested and not a copy of it:
#   6. a main update through bx plans its range as a landing
#   7. bx's 2 (a unit not measured) is the hook's 2, never a 0 that would land the item
#   8. bx's 1 is the hook's 1, and its 0 the hook's 0
#   9. a branch push through bx plans without --landing
#  10. in place (no bx), a main update hands the runner --landing, and the runner's 3 is the hook's 3
#  11. in place, a branch push's runner status 2 is the hook's 2, and no --landing
#  12. PREPUSH_FULL=1 on a main update plans every gate the fleet can run (--all --landing), status as is
#  13. a genuine landing queue item (refs/bx-land/main/items/<id>) is published and asks for no gate
#
# The landing queue's refs are classified by bx's description of their kinds (bx-land-refs.sh). The
# fixture states that description as a file, as test-bx-land-refs.sh does, so no case asks a bx-fleet
# this machine may carry, and refs/heads/main is gated whichever way the description reads.
#
# A landing counts no skip as a pass, in the gate library:
#  14-18. a missing tool, or a skip of the gate, is 3 in a landing and the skip it was outside one
#  19-21. a suite case that finds its tool missing is 3 in a landing; a suite's own failure is 1
#  22. the runner exports SCE_GATE_LANDING for --landing
#  23. in a landing, a suite that passes beside a service the gate started returns without waiting for it
#
# A line the landing queue judged is not judged again (`$BX_LAND_PRE_PUSH_VERDICT`, the whole hook):
#  24. a main update the verdict names asks for no gate, where bx would have failed it
#  25. and the hook says the queue judged it
#  26. the first word of a verdict's line is a name the pushing side chose, and is not compared
#  27. a verdict for another value of main (the target moved) leaves the push judged as a landing
#  28. a verdict for another commit does too
#  29. a verdict of another format names nothing
#  30. a verdict that cannot be read names nothing
#  31. a verdict that holds its first line alone names nothing
#  32. PREPUSH_FULL=1 plans every gate whatever the verdict names
#  33. a judged main update beside a branch judges the branch alone, and not as a landing
#
# A plan bx runs sees no variable of the push, so the hook says which it sets (the whole hook):
#  39. a variable that names what some gate judges is said to the plan by its name, never its value
#  40. set to nothing, it is not
#  41. in place, the runner reads the environment itself and is told nothing
#  42. a gate table that cannot be asked stops the push with 2, and asks bx for nothing
#
# A push publishes the formal modules its own semantics writes (formal-modules-gate.sh, the whole hook; the
# repository of the cases above holds no docs/formal, and each of them passes this check):
#  44. an item whose semantics moved and whose generated module did not is refused, asking for no gate
#  45. and the refusal names the module, the action that writes it and the bullet its commit carries
#  46. a push of main at the same commit is refused before any gate is asked
#  47. the item whose module was written again is pushed
#
# An item is asked the cheap text gates of its change as it is submitted (submission_gates.py, the whole
# hook, with gates of the fixture's own):
#  48. a gate that finds the change wrong refuses the push
#  49. and the refusal names the gate and holds the gate's own words, the file among them
#  50. gates that pass let it go, the cheapest asked first
#  51. and the seconds of each are said
#  52. a red gate does not keep the next one from being asked
#  53. a change no such gate reads asks none, and neither does a gate that is not one of them
#  54. a file moved out of what a gate reads asks that gate
#  55-58. a tracked edit, an untracked file, a commit that is not HEAD and a branch this checkout does not
#         know ask none; each is said and the push goes
#  59. a gate that could not run (3) is said, with its words, and refuses nothing
#  60. neither does a gate that ended in another way
#  61. a gate that is not done in the time of all of them is stopped and the next ones are named
#  62. and nothing it started is left running
#  63. a registry that cannot be read is said and refuses nothing
#  64. a push that is no item asks none of them, and says nothing of them
#  65. nor does an item bx does not describe, which every gate its change reaches is run for
#
# A file a push moves is a change to the gate whose trigger it left:
#  66. the runner plans that gate for the range, and the one whose trigger it came to (scripts/gate
#      itself, over the fixture's gates)
#  67. and the hook names the one hosted CI runs for it
#
# Usage: tools/git-hooks/test-prepush-gates.sh   (no network, no build; a few seconds)

set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=tools/git-hooks/prepush-gates.sh
source "$HERE/prepush-gates.sh"
# shellcheck source=tools/git-hooks/ident-gate.sh
source "$HERE/ident-gate.sh"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
Z=0000000000000000000000000000000000000000
A=1111111111111111111111111111111111111111
B=2222222222222222222222222222222222222222

fails=0
pass() { printf 'PASS %s\n' "$1"; }
fail() { printf 'FAIL %s: %s\n' "$1" "$2"; fails=$((fails + 1)); }

# select_case <name> <want: landing|none> <pushed lines>
select_case() {
    local name="$1" want="$2" lines="$3" got=none
    prepush_select_refs <<<"$lines"
    (( ${#PREPUSH_SELECT_ARGS[@]} )) && got="${PREPUSH_SELECT_ARGS[*]}"
    [[ "$got" == "--landing" ]] && got=landing
    if [[ "$got" == "$want" ]]; then pass "$name"; else fail "$name" "selection '$got', want '$want'"; fi
}

select_case "1 an update to main says it is a landing" landing "refs/heads/main $A refs/heads/main $B"
select_case "2 a push of another branch does not" none "refs/heads/topic $A refs/heads/topic $B"
select_case "3 a deletion of main does not" none "(delete) $Z refs/heads/main $B"
select_case "4 a branch named mainline does not" none "refs/heads/mainline $A refs/heads/mainline $B"
select_case "5 a branch and main together do" landing "refs/heads/topic $A refs/heads/topic $B
refs/heads/main $A refs/heads/main $B"

# ── The whole hook, on a repository made here ────────────────────────────────────────────────────
#
# The hook files are copied in, since the hook sources its neighbours by its own path, and
# scripts/gate is a stand-in. The copy is of the directory, since the gate table reads its
# entries from `gates/` beside it. Commits are made under the first identity ident-gate.sh accepts, and
# the restricted-term list is one term no fixture holds, so the checks ahead of the gates pass.
REPO="$WORK/repo"
LOG="$WORK/asked"
mkdir -p "$REPO/tools/git-hooks" "$REPO/scripts" "$WORK/bin"
cp -R "$HERE"/. "$REPO/tools/git-hooks/"
# The gates an item is asked as it is submitted are cases 48 to 65, with entries of their own: without
# these here, an item asks the stand-ins nothing.
for entry in "$REPO"/tools/git-hooks/gates/*.py; do
    if grep -q '"at_submission"' "$entry"; then rm -- "$entry"; fi
done
cat >"$REPO/scripts/gate" <<'STUB'
#!/usr/bin/env bash
printf 'runner %s\n' "$*" >>"$PREPUSH_TEST_LOG"
exit "${PREPUSH_TEST_RUNNER_RC:-0}"
STUB
chmod +x "$REPO/scripts/gate"
cat >"$WORK/bin/bx" <<'STUB'
#!/usr/bin/env bash
printf 'bx %s\n' "$*" >>"$PREPUSH_TEST_LOG"
exit "${PREPUSH_TEST_BX_RC:-0}"
STUB
chmod +x "$WORK/bin/bx"
printf 'zz-fixture-term-no-file-here-holds-qq\n' >"$WORK/terms.txt"
# bx's description of the queue's kinds, the item kind as bx describes it (format 1). An item shares
# history with origin/HEAD, is published, and is not gated.
{
    printf '# bx-land-refs 1\n'
    printf 'item\t^refs/bx-land/.+/items/[^/]+$\t-\t-\tshares\t1\t0\n'
} >"$WORK/description.tsv"

EMAIL="${SCE_ALLOWED_IDENT_EMAILS[0]}"
fixture_git() { git -C "$REPO" -c user.name=fixture -c "user.email=$EMAIL" "$@"; }
fixture_git init -q -b main
fixture_git add -A
fixture_git commit -qm "seed"
BASE="$(fixture_git rev-parse HEAD)"
# The remote's main is the seed, as it is when the integrator judges a candidate on top of it.
fixture_git update-ref refs/remotes/origin/main "$BASE"
fixture_git symbolic-ref refs/remotes/origin/HEAD refs/remotes/origin/main
printf 'a change\n' >"$REPO/notes.txt"
fixture_git add notes.txt
fixture_git commit -qm "change"
TIP="$(fixture_git rev-parse HEAD)"

# hook_case <name> <want status> <want asked line> <pushed line> [VAR=value...]
#
# Runs the hook from the fixture with the line on stdin and the variables set, and compares its exit
# status and the one line the stand-ins recorded.
hook_case() {
    local name="$1" want_rc="$2" want_asked="$3" line="$4" rc=0 asked
    shift 4
    : >"$LOG"
    (
        cd "$REPO"
        env -u BX -u PREPUSH_FULL -u SKIP_PREPUSH -u BX_FLEET_BIN -u BX_LAND_PRE_PUSH_VERDICT \
            -u SCE_FLEET_CACHE -u SCE_FLEET_INSTANCE \
            BX_LAND_REFS_DESCRIPTION="$WORK/description.tsv" \
            PREPUSH_TEST_LOG="$LOG" \
            SCE_RESTRICTED_TERMS="$WORK/terms.txt" \
            SCE_RESTRICTED_OVERRIDE_LOG="$WORK/override.log" \
            "$@" bash tools/git-hooks/pre-push origin https://example.invalid/repo.git <<<"$line"
    ) >"$WORK/hook.out" 2>&1 || rc=$?
    asked="$(cat "$LOG")"
    if [[ "$rc" != "$want_rc" ]]; then
        fail "$name" "the hook exited $rc, want $want_rc; its output:"
        sed 's/^/      /' "$WORK/hook.out"
    elif [[ "$asked" != "$want_asked" ]]; then
        fail "$name" "the stand-ins were asked '$asked', want '$want_asked'"
    else
        pass "$name"
    fi
}

MAIN="refs/heads/main $TIP refs/heads/main $BASE"
TOPIC="refs/heads/topic $TIP refs/heads/topic $BASE"
PLAN="bx --checks prepush -- bash scripts/gate --plan"

hook_case "6 a main update through bx plans its range as a landing" 0 \
    "$PLAN --landing --changed-in $BASE..$TIP" "$MAIN" BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0
hook_case "7 bx's 2, a unit not measured, is the hook's 2" 2 \
    "$PLAN --landing --changed-in $BASE..$TIP" "$MAIN" BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=2
hook_case "8 bx's 1 is the hook's 1" 1 \
    "$PLAN --landing --changed-in $BASE..$TIP" "$MAIN" BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=1
hook_case "9 a branch push through bx plans without --landing" 0 \
    "$PLAN --changed-in $BASE..$TIP" "$TOPIC" BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0
hook_case "10 in place, a main update hands the runner --landing, and its 3 is the hook's 3" 3 \
    "runner --landing --changed-in $BASE..$TIP" "$MAIN" PREPUSH_TEST_RUNNER_RC=3
hook_case "11 in place, a branch push's runner 2 is the hook's 2" 2 \
    "runner --changed-in $BASE..$TIP" "$TOPIC" PREPUSH_TEST_RUNNER_RC=2
hook_case "12 PREPUSH_FULL on a main update plans --all --landing, status as is" 2 \
    "$PLAN --all --landing" "$MAIN" BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=2 PREPUSH_FULL=1
# An item's tree is judged on its candidate, by the integrator's own run for refs/heads/main, so its
# push asks the stand-ins nothing, and a bx that would fail says nothing about it.
hook_case "13 a genuine landing queue item asks for no gate" 0 \
    "" "refs/heads/topic $TIP refs/bx-land/main/items/0000000001-abc $Z" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=1

# ── A line the landing queue judged is not judged again ─────────────────────────────────────────
#
# The integrator's landing push names the lines its judgment passed (`$BX_LAND_PRE_PUSH_VERDICT`,
# prepush-gates.sh). Where a case expects no gate the stand-in bx would fail (status 1) and record
# that it was asked, so a hook that still judged the line is red on both counts. The mutant each of
# 24, 26 and 33 turns red on is a hook that walks GATED_REFS as it was classified; 27 and 28 turn
# red on a comparison that leaves the remote sha or the commit out; 29 to 31 on a file trusted
# without its first line.
VERDICT_FORMAT="bx-land-pre-push-verdict 1"
# verdict <file> <line>...  -> the file holding those lines
verdict() {
    local file="$1"
    shift
    printf '%s\n' "$@" >"$file"
}
verdict "$WORK/v-main" "$VERDICT_FORMAT" "$MAIN"
verdict "$WORK/v-named" "$VERDICT_FORMAT" "refs/bx-land/main/candidate $TIP refs/heads/main $BASE"
verdict "$WORK/v-moved" "$VERDICT_FORMAT" "refs/heads/main $TIP refs/heads/main $A"
verdict "$WORK/v-other" "$VERDICT_FORMAT" "refs/heads/main $A refs/heads/main $BASE"
verdict "$WORK/v-format" "bx-land-pre-push-verdict 2" "$MAIN"
verdict "$WORK/v-first-line" "$VERDICT_FORMAT"

hook_case "24 a main update the verdict names asks for no gate" 0 \
    "" "$MAIN" BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=1 BX_LAND_PRE_PUSH_VERDICT="$WORK/v-main"
if grep -q 'the landing queue judged every line of this push' "$WORK/hook.out"; then
    pass "25 and the hook says the queue judged it"
else
    fail "25 and the hook says the queue judged it" "its output:"
    sed 's/^/      /' "$WORK/hook.out"
fi
hook_case "26 the first word of a verdict's line is not compared" 0 \
    "" "$MAIN" BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=1 BX_LAND_PRE_PUSH_VERDICT="$WORK/v-named"
hook_case "27 a verdict for another value of main leaves the push judged as a landing" 0 \
    "$PLAN --landing --changed-in $BASE..$TIP" "$MAIN" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0 BX_LAND_PRE_PUSH_VERDICT="$WORK/v-moved"
hook_case "28 a verdict for another commit does too" 0 \
    "$PLAN --landing --changed-in $BASE..$TIP" "$MAIN" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0 BX_LAND_PRE_PUSH_VERDICT="$WORK/v-other"
hook_case "29 a verdict of another format names nothing" 0 \
    "$PLAN --landing --changed-in $BASE..$TIP" "$MAIN" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0 BX_LAND_PRE_PUSH_VERDICT="$WORK/v-format"
hook_case "30 a verdict that cannot be read names nothing" 0 \
    "$PLAN --landing --changed-in $BASE..$TIP" "$MAIN" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0 BX_LAND_PRE_PUSH_VERDICT="$WORK/v-absent"
hook_case "31 a verdict that holds its first line alone names nothing" 0 \
    "$PLAN --landing --changed-in $BASE..$TIP" "$MAIN" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0 BX_LAND_PRE_PUSH_VERDICT="$WORK/v-first-line"
hook_case "32 PREPUSH_FULL plans every gate whatever the verdict names" 2 \
    "$PLAN --all --landing" "$MAIN" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=2 PREPUSH_FULL=1 BX_LAND_PRE_PUSH_VERDICT="$WORK/v-main"
hook_case "33 a judged main update beside a branch judges the branch alone" 0 \
    "$PLAN --changed-in $BASE..$TIP" "$MAIN"$'\n'"$TOPIC" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0 BX_LAND_PRE_PUSH_VERDICT="$WORK/v-main"

# ── What this environment gives the gates to judge, said to a plan bx runs ───────────────────────
#
# `SCE_FLEET_CACHE` names the fleet cache `generated-deterministic` compares with, and
# `SCE_FLEET_INSTANCE` only which part of it, which no gate waits for. 39 turns red on a hook that
# says nothing or says a value, 40 on one that says a name set to nothing, 42 on one that takes a
# table it could not read for a push that was given nothing.
hook_case "39 a variable that names what some gate judges is said to the plan by its name" 0 \
    "$PLAN --landing --changed-in $BASE..$TIP --given SCE_FLEET_CACHE" "$MAIN" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0 SCE_FLEET_CACHE=http://fleet.invalid SCE_FLEET_INSTANCE=one
hook_case "40 set to nothing, it is not said" 0 \
    "$PLAN --landing --changed-in $BASE..$TIP" "$MAIN" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0 SCE_FLEET_CACHE=
hook_case "41 in place, the runner reads the environment itself" 0 \
    "runner --landing --changed-in $BASE..$TIP" "$MAIN" SCE_FLEET_CACHE=http://fleet.invalid
# The function alone, since a hook whose table is gone from its tree stops earlier, at the tree that
# is not the pushed commit's.
: >"$LOG"
table_rc=0
(
    export PREPUSH_TEST_LOG="$LOG" PREPUSH_TEST_BX_RC=0
    BX="$WORK/bin/bx" PREPUSH_GATE_TABLE="$WORK/no-table.py" run_gates --landing
) >"$WORK/hook.out" 2>&1 || table_rc=$?
if [[ "$table_rc" == 2 && ! -s "$LOG" ]] && grep -q 'could not say what this environment gives' "$WORK/hook.out"; then
    pass "42 a gate table that cannot be asked stops the push with 2, and asks bx for nothing"
else
    fail "42 a gate table that cannot be asked stops the push with 2, and asks bx for nothing" \
        "run_gates ended $table_rc having asked '$(cat "$LOG")'; its output:"
    sed 's/^/      /' "$WORK/hook.out"
fi

# ── The formal modules a push publishes are the ones its own semantics writes ───────────────────
#
# The semantics here is one module, and the generated module M names its digest, which is written
# out below as formal-modules-gate.sh's reader is to find it. HEAD is the commit each case pushes, so
# a hook that did not ask would hand 46 to bx: what 44 and 46 turn red on is the hook's loop, and 47
# on a check that refuses every module.
mkdir -p "$REPO/docs/formal" "$REPO/sce-build/crates/formal/src/formal"
cat >"$REPO/sce-build/crates/formal/src/formal/semantics.rs" <<'RS'
semantics_modules! {
    "AppendixD" => "docs/formal/AppendixD.tla",
}
pub(super) const SEMANTICS_MARK: &str = "\\* sce-semantics-sha256: ";
pub(super) const WRITTEN_BY_MODEL: &str = "`sce-codegen model";
pub(super) const NEVER_EDITED: &str = "regenerate it, never edit it";
RS
# commit_semantics <message>: what the fixture holds, committed; its id in $COMMITTED.
commit_semantics() {
    fixture_git add -A
    fixture_git commit -qm "$1"
    COMMITTED="$(fixture_git rev-parse HEAD)"
}
# write_module: M as the generator writes it from the semantics the fixture holds now.
write_module() {
    local digest
    digest="$({ printf 'AppendixD\0'; cat "$REPO/docs/formal/AppendixD.tla"; printf '\0'; } | sha256sum)"
    cat >"$REPO/docs/formal/M.tla" <<TLA
---- MODULE M ----
\* sce-semantics-sha256: ${digest%% *}
EXTENDS AppendixD
====
TLA
}
fixture_git checkout -q -b formal
printf -- '---- MODULE AppendixD ----\n====\n' >"$REPO/docs/formal/AppendixD.tla"
write_module
commit_semantics "a semantics and the module written from it"
printf -- '---- MODULE AppendixD ----\nCONSTANT Takers\n====\n' >"$REPO/docs/formal/AppendixD.tla"
commit_semantics "a constant of the semantics"
STALE="$COMMITTED"
hook_case "44 an item whose semantics moved without its generated module is refused" 1 \
    "" "refs/heads/formal $STALE refs/bx-land/main/items/0000000002-def $Z" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0
if grep -q 'docs/formal/M\.tla names ' "$WORK/hook.out" \
    && grep -q 'bx --action regen-trees' "$WORK/hook.out" && grep -q -e '- Spec: <why>' "$WORK/hook.out"; then
    pass "45 and the refusal says which module, what writes it and how it is committed"
else
    fail "45 and the refusal says which module, what writes it and how it is committed" "its output:"
    sed 's/^/      /' "$WORK/hook.out"
fi
hook_case "46 a push of main at the same commit is refused before any gate is asked" 1 \
    "" "refs/heads/main $STALE refs/heads/main $BASE" BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=0
write_module
commit_semantics "the module written again"
hook_case "47 the item whose module was written again is pushed" 0 \
    "" "refs/heads/formal $COMMITTED refs/bx-land/main/items/0000000003-fed $Z" \
    BX="$WORK/bin/bx" PREPUSH_TEST_BX_RC=1

# ── The cheap text gates of an item's change, as it is submitted ────────────────────────────────
#
# The gates are the fixture's: `words` and `tables` are asked at submission, `apart` reads what they
# read and is not. The stand-in runner says what each does (`PREPUSH_TEST_UNITS`, `<slug>=<status>` or
# `<slug>=hangs`, a pass otherwise), and all of them together have three seconds. Each case turns red on
# the hook without the stage, or on a stage that:
#   48 goes on after a red; 49 keeps the gate's words to itself; 50 asks in another order; 51 times
#   none; 52 stops at the first red; 53 asks every member, or every gate the change reaches; 54 reads
#   the paths of a rename as git's default does, the new one alone; 55 to 57 judges a checkout that is
#   not the commit; 58 takes a branch it does not know for a change of nothing, unsaid; 59, 60 and 63
#   refuses where it has no verdict; 61 waits for the gate; 62 stops the gate alone and not what it
#   started; 64 and 65 is handed what the gates are run for anyway.
fixture_git checkout -q -b submitted main
rm -- "$REPO"/tools/git-hooks/gates/*.py
sed -i 's/^SUBMISSION_STAGE_S = .*/SUBMISSION_STAGE_S = 3/' "$REPO/tools/git-hooks/gate_registry.py"
cat >"$REPO/scripts/gate" <<'STUB'
#!/usr/bin/env bash
printf 'runner %s\n' "$*" >>"$PREPUSH_TEST_LOG"
[[ "$1" == --unit ]] || exit 0
for does in ${PREPUSH_TEST_UNITS:-}; do
    [[ "${does%%=*}" == "$2" ]] || continue
    if [[ "${does#*=}" == hangs ]]; then
        sleep 60 &
        printf '%s\n' "$!" >"$PREPUSH_TEST_LOG.child"
        wait
    fi
    echo "words/a.txt:7: what $2 says"
    exit "${does#*=}"
done
STUB
# entry <slug> <trigger> <what it says of a submission>
entry() {
    cat >"$REPO/tools/git-hooks/gates/$1.py" <<PY
{
    "local": ["$2"],
    "summary": "a gate of the fixture",
    "cost_s": 1,
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    $3,
}
PY
}
entry words 'words/**' '"at_submission": {"warm_s": 2, "why": "of the fixture"}'
entry tables '*/*.txt' '"at_submission": {"warm_s": 1, "why": "of the fixture"}'
entry apart 'words/**' '"not_at_submission": "of the fixture"'
mkdir -p "$REPO/words" "$REPO/other"
printf 'a text no change here touches\n' >"$REPO/words/moved.md"
commit_semantics "the gates of the fixture"
fixture_git update-ref refs/remotes/origin/main "$COMMITTED"
UPON="$COMMITTED"
printf 'a\n' >"$REPO/words/a.txt"
commit_semantics "a text both gates read"
BOTH="$COMMITTED"
# submitted_case <name> <want status> <want asked> <commit> <want said, a grep pattern or -> [VAR=value...]
submitted_case() {
    local name="$1" want_rc="$2" want_asked="$3" commit="$4" want_said="$5" before="$fails"
    shift 5
    hook_case "$name" "$want_rc" "$want_asked" \
        "refs/heads/submitted $commit refs/bx-land/${SUBMITTED_TO:-main}/items/0000000004-abc $Z" "$@"
    if [[ "$fails" == "$before" && "$want_said" != - ]] && ! grep -q -e "$want_said" "$WORK/hook.out"; then
        fail "$name" "it did not say '$want_said'; its output:"
        sed 's/^/      /' "$WORK/hook.out"
    fi
}
ASKED_BOTH=$'runner --unit tables\nrunner --unit words'
submitted_case "48 an item whose change a cheap text gate refuses is refused" 1 \
    "$ASKED_BOTH" "$BOTH" - PREPUSH_TEST_UNITS="words=1"
if grep -q 'not submitted: words refuses this change' "$WORK/hook.out" \
    && grep -q '^words/a\.txt:7: what words says$' "$WORK/hook.out"; then
    pass "49 and the refusal names the gate and holds its words"
else
    fail "49 and the refusal names the gate and holds its words" "its output:"
    sed 's/^/      /' "$WORK/hook.out"
fi
submitted_case "50 gates that pass let it go, the cheapest asked first" 0 "$ASKED_BOTH" "$BOTH" -
if grep -Eq '  tables  [0-9]+\.[0-9] s  passed$' "$WORK/hook.out" \
    && grep -Eq '  words  [0-9]+\.[0-9] s  passed$' "$WORK/hook.out"; then
    pass "51 and the seconds of each are said"
else
    fail "51 and the seconds of each are said" "its output:"
    sed 's/^/      /' "$WORK/hook.out"
fi
submitted_case "52 a red gate does not keep the next one from being asked" 1 \
    "$ASKED_BOTH" "$BOTH" 'not submitted: tables words refuses' PREPUSH_TEST_UNITS="tables=1 words=1"
printf 'an edit\n' >>"$REPO/words/a.txt"
submitted_case "55 a tracked edit asks none, and is said" 0 "" "$BOTH" \
    'left to the queue: the checkout differs from the commit submitted (words/a\.txt)' PREPUSH_TEST_UNITS="words=1"
fixture_git checkout -q -- words/a.txt
printf 'new\n' >"$REPO/words/untracked.txt"
submitted_case "56 an untracked file asks none, and is said" 0 "" "$BOTH" \
    'the checkout differs from the commit submitted (words/untracked\.txt)' PREPUSH_TEST_UNITS="words=1"
rm -- "$REPO/words/untracked.txt"
SUBMITTED_TO=release/1.x submitted_case "58 a branch this checkout does not know asks none, and is said" 0 "" \
    "$BOTH" 'this checkout knows no commit release/1\.x shares with' PREPUSH_TEST_UNITS="words=1"
submitted_case "59 a gate that could not run is said and refuses nothing" 0 "$ASKED_BOTH" "$BOTH" \
    '  words  .* could not run here' PREPUSH_TEST_UNITS="words=3"
submitted_case "60 a gate that ended in another way refuses nothing" 0 "$ASKED_BOTH" "$BOTH" \
    '  words  .* ended 2 with no verdict' PREPUSH_TEST_UNITS="words=2"
submitted_case "61 a gate that is not done in time is stopped, and the next ones are named" 0 \
    "runner --unit tables" "$BOTH" 'left to the queue, the 3 s .* being over: words$' \
    PREPUSH_TEST_UNITS="tables=hangs"
if [[ -s "$LOG.child" ]] && ! kill -0 "$(cat "$LOG.child")" 2>/dev/null; then
    pass "62 and nothing it started is left running"
else
    fail "62 and nothing it started is left running" "its child is $(cat "$LOG.child" 2>/dev/null || echo unknown)"
fi
hook_case "64 a push that is no item asks none of them" 0 "runner --changed-in $UPON..$BOTH" \
    "refs/heads/submitted $BOTH refs/heads/submitted $UPON" PREPUSH_TEST_UNITS="words=1"
if grep -q 'asked as an item is submitted' "$WORK/hook.out"; then
    fail "64 and says nothing of them" "its output:"
    sed 's/^/      /' "$WORK/hook.out"
else
    pass "64 and says nothing of them"
fi
submitted_case "65 an item bx does not describe asks none of them apart" 0 \
    "runner --changed-in $UPON..$BOTH" "$BOTH" 'its kind cannot be told' \
    PREPUSH_TEST_UNITS="words=1" BX_LAND_REFS_DESCRIPTION="$WORK/no-description.tsv"
fixture_git checkout -q -b unread "$UPON"
printf 'b\n' >"$REPO/other/b.md"
commit_semantics "a text no gate reads"
submitted_case "53 a change no such gate reads asks none" 0 "" "$COMMITTED" \
    'no gate asked as an item is submitted reads any of its 1 changed path' PREPUSH_TEST_UNITS="words=1"
submitted_case "57 a commit that is not HEAD asks none, and is said" 0 "" "$BOTH" \
    'is submitted from a checkout of another commit' PREPUSH_TEST_UNITS="words=1"
fixture_git mv words/moved.md other/moved.md
commit_semantics "a text moved out of what a gate reads"
submitted_case "54 a file moved out of what a gate reads asks that gate" 1 "runner --unit words" \
    "$COMMITTED" - PREPUSH_TEST_UNITS="words=1"
# ── A file a push moves is a change to what it left ─────────────────────────────────────────────
#
# `words` and `audited`, which hosted CI alone runs, read `words/**`, and the push moves a file out of
# it to a path `tables` reads, since a path no gate reads would select every gate. 66 asks the runner of this checkout for its plan, in a clone of the fixture: the registry there is
# this checkout's too, less its self-test, which is of the tree's own gates and not of the fixture's. 66
# turns red on a runner that lists the range as git does by default, the moved file by its new path
# alone, and 67 on a hook that does.
cat >"$REPO/tools/git-hooks/gates/audited.py" <<'PY'
{
    "workflows": ["audited.yml"],
    "summary": "a gate of the fixture that hosted CI alone runs",
    "cost_s": 1,
    "ci_only": "of the fixture",
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
}
PY
mkdir -p "$REPO/.github/workflows"
cat >"$REPO/.github/workflows/audited.yml" <<'YAML'
name: audited
on:
  push:
    branches: [main]
    paths:
      - 'words/**'
jobs: {}
YAML
printf 'a text that is the same wherever it stands\n' >"$REPO/words/left.md"
commit_semantics "a gate hosted CI runs, and a text it reads"
HELD="$COMMITTED"
fixture_git mv words/left.md other/left.txt
commit_semantics "the text moved out of what both gates read"
RUNNER_AT="$WORK/runner"
git clone -q "$REPO" "$RUNNER_AT"
cp "$HERE/../../scripts/gate" "$RUNNER_AT/scripts/gate"
cp -R "$HERE/../../scripts/lib" "$RUNNER_AT/scripts/lib"
cp "$HERE/../../rust-toolchain.toml" "$RUNNER_AT/"
mv "$RUNNER_AT/tools/git-hooks/gate_registry.py" "$RUNNER_AT/tools/git-hooks/registry_itself.py"
cat >"$RUNNER_AT/tools/git-hooks/gate_registry.py" <<'PY'
import sys

sys.argv = [word for word in sys.argv if word != "--exercised"]
import registry_itself

sys.exit(registry_itself.main())
PY
planned=0
(cd "$RUNNER_AT" && bash scripts/gate --plan --changed-in "$HELD..$COMMITTED") \
    >"$WORK/plan.out" 2>"$WORK/plan.err" || planned=$?
if [[ "$planned" == 0 ]] && grep -q -e '--unit", "words"' "$WORK/plan.out" \
    && grep -q -e '--unit", "tables"' "$WORK/plan.out" \
    && ! grep -q 'running every gate' "$WORK/plan.err"; then
    pass "66 a file moved from one gate's trigger to another's selects both"
else
    fail "66 a file moved from one gate's trigger to another's selects both" \
        "the runner ended $planned; its plan and its words:"
    sed 's/^/      /' "$WORK/plan.out" "$WORK/plan.err"
fi
hook_case "67 a push that moves the file is handed the range" 0 "runner --changed-in $HELD..$COMMITTED" \
    "refs/heads/unread $COMMITTED refs/heads/unread $HELD"
if grep -Eq '^ +audited +audited\.yml$' "$WORK/hook.out"; then
    pass "67 and names the gate hosted CI runs for what it left"
else
    fail "67 and names the gate hosted CI runs for what it left" "its output:"
    sed 's/^/      /' "$WORK/hook.out"
fi

printf '{\n' >"$REPO/tools/git-hooks/gates/words.py"
commit_semantics "an entry nothing can read"
submitted_case "63 a registry that cannot be read is said and refuses nothing" 0 "" "$COMMITTED" \
    'gave no answer (status 3): the queue judges them' PREPUSH_TEST_UNITS="words=1"

# ── A landing counts no skip as a pass (scripts/gates/lib.sh) ────────────────────────────────────
#
# The skip sites of the gate library, sourced from this checkout and driven with a tool no machine
# has. In a landing (SCE_GATE_LANDING, which `scripts/gate --landing` exports) a skip ends 3, could
# not run, which bx reports as not measured; outside one it stays the skip it was. The mutant each
# landing case turns red on is the old `exit 0`.
LIB="$(cd "$HERE/../.." && pwd)/scripts/gates/lib.sh"
ABSENT="no-such-tool-in-this-fixture-qq"
cat >"$WORK/bin/suite-needs-a-tool" <<'STUB'
#!/usr/bin/env bash
# A suite whose case finds its tool missing: it skips, or fails naming the variable when told to.
if [[ -n "${SCE_REQUIRE_TOOLS:-}" ]]; then
    echo "case: tool not on PATH and SCE_REQUIRE_TOOLS is set"
    exit 101
fi
echo "warning: case skipped"
exit 0
STUB
cat >"$WORK/bin/suite-that-fails" <<'STUB'
#!/usr/bin/env bash
echo "case: assertion failed"
exit 101
STUB
cat >"$WORK/bin/suite-that-passes" <<'STUB'
#!/usr/bin/env bash
echo "case: passed"
exit 0
STUB
chmod +x "$WORK/bin/suite-needs-a-tool" "$WORK/bin/suite-that-fails" "$WORK/bin/suite-that-passes"

# lib_case <name> <want status> <shell text run after sourcing the library> [VAR=value...]
lib_case() {
    local name="$1" want_rc="$2" body="$3" rc=0
    shift 3
    env -u SCE_GATE_LANDING -u SCE_REQUIRE_TOOLS "$@" \
        bash -c 'source "$1"; eval "$2"' _ "$LIB" "$body" >"$WORK/lib.out" 2>&1 || rc=$?
    if [[ "$rc" == "$want_rc" ]]; then
        pass "$name"
    else
        fail "$name" "exited $rc, want $want_rc; its output:"
        sed 's/^/      /' "$WORK/lib.out"
    fi
}

lib_case "14 in a landing, a missing tool is could not run (3), never a skip's 0" 3 \
    "sce_gate_requires_tool $ABSENT some-package; exit 9" SCE_GATE_LANDING=1
lib_case "15 outside a landing, the same missing tool ends the gate as a skip (0)" 0 \
    "sce_gate_requires_tool $ABSENT some-package; exit 9"
lib_case "16 outside a landing, SCE_REQUIRE_TOOLS still makes it a failure (1)" 1 \
    "sce_gate_requires_tool $ABSENT some-package; exit 9" SCE_REQUIRE_TOOLS=1
lib_case "17 in a landing, a skip of the gate is could not run (3)" 3 \
    "sce_gate_skip 'the thing is not here.'" SCE_GATE_LANDING=1
lib_case "18 outside a landing, a skip of the gate is a skip (0)" 0 \
    "sce_gate_skip 'the thing is not here.'"
lib_case "43 in a landing, what the tree answers ends a gate as a pass (0)" 0 \
    "sce_gate_judged 'the shard holds no test'; exit 9" SCE_GATE_LANDING=1
lib_case "19 in a landing, a suite case that finds its tool missing is could not run (3)" 3 \
    "sce_gate_run_suite 'the suite' '$WORK/bin/suite-needs-a-tool'" SCE_GATE_LANDING=1
lib_case "20 in a landing, a suite that fails on its own is the tree's failure (1)" 1 \
    "sce_gate_run_suite 'the suite' '$WORK/bin/suite-that-fails'" SCE_GATE_LANDING=1
lib_case "21 outside a landing, a suite case that skips passes as it always has (0)" 0 \
    "sce_gate_run_suite 'the suite' '$WORK/bin/suite-needs-a-tool'"

# A formal judge that judged nothing says why by its status (SCE_ERROR_CONTRACT.md §6), and the
# library says it on: a tool that lacked memory, or that a clock ended, is never a tool to install.
# A case turns red if its status falls through to the gate's own verdict, or if a run that lacked
# memory or time is reported by the words of a missing tool.
lib_case "34 a formal judge with no tool is could not run (3)" 3 \
    "sce_gate_judge_ran 15 'install the tool'; exit 9"
if grep -q 'install the tool' "$WORK/lib.out"; then
    pass "35 and says what the gate asks to be installed"
else
    fail "35 and says what the gate asks to be installed" "its output:"
    sed 's/^/      /' "$WORK/lib.out"
fi
for judged_nothing in "16 ran out of the memory" "17 a clock ended a tool"; do
    lib_case "36 a formal judge that left with ${judged_nothing%% *} is could not run (3)" 3 \
        "sce_gate_judge_ran ${judged_nothing%% *} 'install the tool'; exit 9"
    if grep -q "${judged_nothing#* }" "$WORK/lib.out" && ! grep -q 'install the tool' "$WORK/lib.out"; then
        pass "37 and says '${judged_nothing#* }', and asks for no install"
    else
        fail "37 and says '${judged_nothing#* }', and asks for no install" "its output:"
        sed 's/^/      /' "$WORK/lib.out"
    fi
done
lib_case "38 a formal judge's verdict is the gate's to read" 9 \
    "sce_gate_judge_ran 0 'install the tool'; sce_gate_judge_ran 1 'install the tool'; exit 9"

# A gate that runs a suite also starts services it stops at its own exit (the W3C HTTP fixture
# server of `workspace-tests`). The library's suite runner must not wait for them: a landing's unit
# that does never ends, and the machine's idle limit ends it. The service here lives 60 s, and the
# suite is over in under one, so a runner that waits for it takes the minute and the case is red.
# The service is a child of the shell that runs the suite, which is what a bare `wait` waits for.
service_body='sleep 60 >/dev/null 2>&1 & sce_gate_on_exit "kill $! 2>/dev/null"; sce_gate_run_suite "the suite" "$SUITE"; (( SECONDS < 30 ))'
lib_case "23 in a landing, a suite that passes beside a service of the gate's returns" 0 \
    "$service_body" SCE_GATE_LANDING=1 SUITE="$WORK/bin/suite-that-passes"

# The runner is what turns `--landing` into SCE_GATE_LANDING for every gate it starts.
if grep -q '^    export SCE_GATE_LANDING=1$' "$HERE/../../scripts/gate"; then
    pass "22 the runner exports SCE_GATE_LANDING for --landing"
else
    fail "22 the runner exports SCE_GATE_LANDING for --landing" "scripts/gate no longer exports it"
fi

exit "$fails"
