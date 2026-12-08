#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The commit hook's stage of staged mutation anchors (pre-commit Stage 5,
# scripts/gates/mutation-cases.sh --staged), on a repository made here that
# holds the harness, the gate and a corpus of four casefiles:
#
#   rule.cases     quotes src/rule.txt
#   stale.cases    quotes src/other.txt with an anchor that file never held
#   moved.cases    quotes src/elsewhere.txt, then is rewritten to quote src/rule.txt
#   many.cases     declares 'src/many/*.txt', a set no casefile's text spells
#
#   1. a staged edit that moves rule.cases' anchor is refused, naming the
#      casefile, the file it quotes and the anchor
#   2. a staged edit that keeps the anchor passes; stale.cases, which reaches
#      no staged file, is not read (it would refuse)
#   3. a staged file no casefile quotes passes without a check
#   4. a staged casefile is checked itself: stale.cases staged is refused
#   5. a casefile whose bytes changed is declared again, not read from the
#      answer kept for its old bytes: moved.cases, now quoting src/rule.txt,
#      is refused when src/rule.txt moves its anchor
#   6. a casefile whose targets come from a glob is reached by a file the
#      glob matched, through the answer kept by an earlier run
#   7. the hook itself refuses the commit of case 1 at Stage 5
#   8. the hook itself passes the commit of case 2 through Stage 5
#
# The casefiles are ctest-run, so `--check` reads their anchors and the oracle
# they name and reports their selector as not checked: the repository has no
# configured build tree, and nothing here configures or builds one. `cargo` is
# a stand-in on PATH: the hook's format stage asks it, and the harness asks it
# for the workspace's test sources, which this repository has none of; the
# real one is never reached.
#
# Usage: tools/git-hooks/test-mutation-anchors-staged.sh   (no network, no build)

set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# Nothing of the caller's git invocation reaches the repository made here: run
# from a hook, these would point every command below at the caller's index.
unset GIT_DIR GIT_INDEX_FILE GIT_WORK_TREE GIT_OBJECT_DIRECTORY \
      GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL
export HOME="$WORK/home"
export SCE_MUTATION_INFLIGHT_DIR="$WORK/inflight"
mkdir -p "$HOME" "$SCE_MUTATION_INFLIGHT_DIR" "$WORK/bin"
cat >"$WORK/bin/cargo" <<'SH'
#!/usr/bin/env bash
# A stand-in: the format check has nothing to format, anything else is refused.
[[ "${1:-}" == fmt ]] && exit 0
echo "cargo stand-in: $* is not answered here" >&2
exit 1
SH
chmod +x "$WORK/bin/cargo"
export PATH="$WORK/bin:$PATH"
printf '# One extended regex per line.\nSYNTHETIC_TERM_NO_FIXTURE_CARRIES\n' >"$WORK/terms.txt"
export SCE_RESTRICTED_TERMS="$WORK/terms.txt"

REPO="$WORK/repo"
mkdir -p "$REPO/scripts/gates" "$REPO/tools" "$REPO/src/many" "$REPO/tests" \
         "$REPO/sce-build/tests/mutations"
cp "$ROOT/scripts/mutate" "$REPO/scripts/"
cp -R "$ROOT/scripts/lib" "$REPO/scripts/"
cp "$ROOT/scripts/gates/lib.sh" "$ROOT/scripts/gates/mutation-cases.sh" "$REPO/scripts/gates/"
cp -R "$ROOT/tools/git-hooks" "$REPO/tools/"
cd "$REPO"
git init -q -b main
email="$(bash -c 'source "$1"; printf "%s" "${SCE_ALLOWED_IDENT_EMAILS[0]}"' _ tools/git-hooks/ident-gate.sh)"
git config user.name "sce fixture"
git config user.email "$email"

printf 'answer = yes\n' >src/rule.txt
printf 'answer = maybe\n' >src/other.txt
printf 'answer = later\n' >src/elsewhere.txt
printf 'answer = one\n' >src/many/one.txt
printf 'README\n' >README.txt
printf 'the oracle\n' >tests/rule_test.txt

# casefile <name> <target declaration> <file the case edits> <anchor>
casefile() {
    cat >"sce-build/tests/mutations/$1.cases" <<CASES
# A fixture casefile of tools/git-hooks/test-mutation-anchors-staged.sh.

mutation_ctest --test-dir build -R '^rule_test\$'
$2
mutation_oracles tests/rule_test.txt

mutation_case "the answer changes" <<'PY'
edit("$3", "$4\n", "answer = no\n")
PY
CASES
}
casefile rule "mutation_targets src/rule.txt" src/rule.txt "answer = yes"
casefile stale "mutation_targets src/other.txt" src/other.txt "answer = never"
casefile moved "mutation_targets src/elsewhere.txt" src/elsewhere.txt "answer = later"
casefile many "mutation_targets_glob 'src/many/*.txt'" src/many/one.txt "answer = one"
git add -A
git commit -q -m "fixture"

failures=0
fail() {
    printf 'FAIL %s\n' "$1" >&2
    failures=$((failures + 1))
}
# The gate's staged mode and the whole hook, each leaving what it said in $out.
staged_gate() {
    local rc=0
    out="$(bash scripts/gates/mutation-cases.sh --staged 2>&1)" || rc=$?
    return "$rc"
}
hook() {
    local rc=0
    out="$(bash tools/git-hooks/pre-commit 2>&1)" || rc=$?
    return "$rc"
}
back_to_head() {
    git reset -q --hard HEAD
}

# 1
printf 'answer = perhaps\n' >src/rule.txt
git add src/rule.txt
if staged_gate; then
    fail "1: a staged edit that moves an anchor passed: $out"
fi
[[ "$out" == *"FAIL: sce-build/tests/mutations/rule.cases (it quotes src/rule.txt)"* ]] \
    || fail "1: the refusal does not name the casefile and the file it quotes: $out"
[[ "$out" == *"anchor not found in src/rule.txt"*"answer = yes"* ]] \
    || fail "1: the refusal does not quote the stale anchor: $out"
[[ "$out" != *"stale.cases"* ]] \
    || fail "1: a casefile that quotes no staged file was checked: $out"
back_to_head

# 2
printf 'answer = yes\nreason = none\n' >src/rule.txt
git add src/rule.txt
staged_gate || fail "2: a staged edit that keeps the anchor was refused: $out"
[[ "$out" == *"1 casefile(s) that quote a staged file still apply"* ]] \
    || fail "2: the stage did not check the one casefile the edit reaches: $out"
back_to_head

# 3
printf 'README, again\n' >README.txt
git add README.txt
staged_gate || fail "3: a file no casefile quotes was refused: $out"
[[ "$out" != *"casefile(s)"* ]] \
    || fail "3: a casefile was checked for a file none of them quotes: $out"
back_to_head

# 4
printf '# a staged edit of the casefile\n' >>sce-build/tests/mutations/stale.cases
git add sce-build/tests/mutations/stale.cases
if staged_gate; then
    fail "4: a staged casefile that no longer applies passed: $out"
fi
[[ "$out" == *"FAIL: sce-build/tests/mutations/stale.cases"* ]] \
    || fail "4: the refusal does not name the staged casefile: $out"
back_to_head

# 5: the answers for moved.cases' old bytes were written by the runs above.
casefile moved "mutation_targets src/rule.txt" src/rule.txt "answer = yes"
git add -A
git commit -q -m "moved quotes src/rule.txt"
printf 'answer = perhaps\n' >src/rule.txt
git add src/rule.txt
if staged_gate; then
    fail "5: a casefile read from the answer kept for its old bytes passed: $out"
fi
[[ "$out" == *"FAIL: sce-build/tests/mutations/moved.cases"* ]] \
    || fail "5: the casefile that now quotes the staged file was not checked: $out"
back_to_head

# 6
printf 'answer = two\n' >src/many/one.txt
git add src/many/one.txt
if staged_gate; then
    fail "6: a staged edit that moves a glob casefile's anchor passed: $out"
fi
[[ "$out" == *"FAIL: sce-build/tests/mutations/many.cases (it quotes src/many/one.txt)"* ]] \
    || fail "6: a casefile whose targets come from a glob was not reached: $out"
back_to_head

# 7
printf 'answer = perhaps\n' >src/rule.txt
git add src/rule.txt
if hook; then
    fail "7: the hook let a commit that moves an anchor through: $out"
fi
[[ "$out" == *"Stage 5 (staged mutation anchors) FAILED"* ]] \
    || fail "7: the hook did not refuse at the anchor stage: $out"
back_to_head

# 8
printf 'answer = yes\nreason = none\n' >src/rule.txt
git add src/rule.txt
hook || fail "8: the hook refused a commit that keeps every anchor: $out"
[[ "$out" == *"staged mutation anchors"*"all gates passed"* ]] \
    || fail "8: the hook passed without reaching the anchor stage: $out"
back_to_head

if (( failures )); then
    printf '%d case(s) failed\n' "$failures" >&2
    exit 1
fi
echo "staged mutation anchors: 8 cases pass"
