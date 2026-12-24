#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The commit hook's formal isolation (commit-msg, formal-isolation-gate.sh;
# docs/adr/0115, D11), on a repository made here that declares one model, M,
# whose holding run checks the property Safe, and one promise, S. Each commit
# goes through `git commit` and the real commit-msg:
#
#   1. a commit that changes Safe and names no reason is refused, and not made
#   2. the same change with a bullet `- Spec: <why>` is made
#   3. a change of Safe with code beside it is refused, naming the code
#   4. a change of the model alone, with code beside it, is made with no reason
#   5. an amend that puts code beside a change of Safe is refused: the commit
#      judged is the one the amend makes, over HEAD's parent
#   6. an amend that takes the reason out is refused
#   7. a merge that brings a change of Safe and code in two commits is made: a
#      merge is judged by the commits it brings, as the gate judges it
#   8. a `fixup!` commit is not judged: the gate judges the commit it folds into
#   9. where no generator is built from the tree's sources, a commit of case 1
#      is made, and the hook says it was not judged
#  10. a commit that takes a premise on trust in the seams manifest is refused,
#      naming it, though it changes nothing else and gives a reason
#      (docs/adr/0238, D3), and one that takes it off again is made
#
# The generator is the one built from this checkout's sources: SCE_CODEGEN when it
# is set (the gate tree-hygiene sets it), else the shell locator's
# (`sce_codegen_current`); with none the test cannot run, and fails. The
# repository made here carries a stand-in for the locator, which names that
# generator, or none when FIXTURE_CODEGEN is empty, and a stand-in for
# `.claude/hooks/commit_audit.sh` that passes every message: the format is not
# under test. Only commit-msg is installed, with the files it sources.
#
# Usage: tools/git-hooks/test-formal-isolation-commit.sh   (no network, no build)

set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"

if [[ -n "${SCE_CODEGEN:-}" ]]; then
    GENERATOR="$SCE_CODEGEN"
else
    # shellcheck source=scripts/lib/sce_codegen.sh
    GENERATOR="$(source "$ROOT/scripts/lib/sce_codegen.sh" && sce_codegen_current "$ROOT")" || {
        printf 'test-formal-isolation-commit: cannot run: no sce-codegen is built from the sources of %s.\n' "$ROOT" >&2
        printf '  Build it (cargo build --bin sce-codegen --features cli -p sce-build) or name one with SCE_CODEGEN.\n' >&2
        exit 1
    }
fi
[[ -x "$GENERATOR" ]] || {
    printf 'test-formal-isolation-commit: cannot run: %s is no program\n' "$GENERATOR" >&2
    exit 1
}

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# Nothing of the caller's git invocation reaches the repository made here: run
# from a hook, these would point every command below at the caller's index.
unset GIT_DIR GIT_INDEX_FILE GIT_WORK_TREE GIT_OBJECT_DIRECTORY \
      GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL
unset SKIP_COMMIT_MSG SCE_RESTRICTED_OVERRIDE
export HOME="$WORK/home"
mkdir -p "$HOME" "$WORK/hooks"
printf '# One extended regex per line.\nSYNTHETIC_TERM_NO_FIXTURE_CARRIES\n' >"$WORK/terms.txt"
export SCE_RESTRICTED_TERMS="$WORK/terms.txt"
# No host registry: the messages here name no machine, and the one this machine
# may have is not the test's.
export SCE_HOST_REGISTRY="$WORK/no-registry"
export FIXTURE_CODEGEN="$GENERATOR"

# commit-msg and every file beside it, but the other hooks: what is under test
# is the commit-msg stage alone.
for path in "$HERE"/*; do
    if [[ -f "$path" ]]; then
        cp "$path" "$WORK/hooks/"
    fi
done
rm -f "$WORK/hooks/pre-commit" "$WORK/hooks/post-commit" "$WORK/hooks/pre-push"

REPO="$WORK/repo"
mkdir -p "$REPO/docs/formal" "$REPO/scripts/lib" "$REPO/.claude/hooks"
cd "$REPO"
git init -q -b main
git config user.name "sce fixture"
git config user.email "fixture@example.invalid"
git config commit.gpgsign false
git config core.hooksPath "$WORK/hooks"

cat >scripts/lib/sce_codegen.sh <<'SH'
# A stand-in for the shell locator: the generator under test, or none.
sce_codegen_current() {
    [[ -n "${FIXTURE_CODEGEN:-}" ]] || return 1
    printf '%s\n' "$FIXTURE_CODEGEN"
}
SH
cat >.claude/hooks/commit_audit.sh <<'SH'
#!/usr/bin/env bash
# A stand-in: every message passes; the format is not under test.
cat >/dev/null
SH
chmod +x .claude/hooks/commit_audit.sh
printf -- '---- MODULE S ----\nVARIABLES x\nSpec == x = 0\n====\n' >docs/formal/S.tla
printf -- "---- MODULE M ----\nVARIABLES x\nInit == x = 0\n\\\\* what is promised\nSafe == x < 3\nNext == x' = x\n====\n" \
    >docs/formal/M.tla
printf 'SPECIFICATION Spec\nCONSTANTS\n    N = 2\nINVARIANTS\n    Safe\n' >docs/formal/M.cfg
printf '%s\n' '{"models": [{"module": "M", "runs": [{"config": "M.cfg", "expect": "holds", "states": 7}]}, {"module": "S", "abstract": true, "runs": []}]}' \
    >docs/formal/models.json
git add -A
git commit -q --no-verify -m "chore: Begin"

failures=0
fail() {
    printf 'FAIL %s\n' "$1" >&2
    failures=$((failures + 1))
}
# swap <path> <old> <new>: the text of <path> with <old> written as <new>.
swap() {
    local text
    text="$(cat "$1")"
    [[ "$text" == *"$2"* ]] || { printf 'fixture: %s holds no %s\n' "$1" "$2" >&2; exit 1; }
    printf '%s\n' "${text/"$2"/"$3"}" >"$1"
}
# change_id <n>: a Change-Id of its own for each change of the test.
change_id() { printf 'Change-Id: I%040d' "$1"; }
# commit <message> [git commit options...]: what the hooks said in $out; the
# status is git's.
commit() {
    local rc=0 message="$1"
    shift
    printf '%s\n' "$message" >"$WORK/message"
    out="$(git commit -q -F "$WORK/message" "$@" 2>&1)" || rc=$?
    return "$rc"
}
# clean: the work tree and index back at HEAD.
clean() {
    git reset -q --hard
    git clean -qfd
}

reasoned() { printf 'docs: Let the count reach nine\n\n- Spec: the count may reach nine\n\n%s' "$(change_id "$1")"; }
plain() { printf 'feat: Let the count reach nine\n\n- Widen the bound of the count\n\n%s' "$(change_id "$1")"; }

# 1. A property changed with no reason is refused, and the commit is not made.
before="$(git rev-parse HEAD)"
swap docs/formal/M.tla "x < 3" "x < 9"
git add -A
if commit "$(plain 1)"; then
    fail "1: a change of Safe with no reason was made"
elif [[ "$out" != *"gives no reason"* || "$out" != *"M.tla: Safe"* ]]; then
    fail "1: the refusal does not say what the judge says: $out"
fi
[[ "$(git rev-parse HEAD)" == "$before" ]] || fail "1: HEAD moved"

# 2. The same change, with its reason, is made.
if ! commit "$(reasoned 2)"; then
    fail "2: a change of Safe for a reason was refused: $out"
fi
[[ "$(git rev-parse HEAD)" != "$before" ]] || fail "2: HEAD did not move"

# 3. A property changed with code beside it is refused, naming the code.
swap docs/formal/M.tla "x < 9" "x < 11"
printf 'fn f() {}\n' >code.rs
git add -A
if commit "$(reasoned 3)"; then
    fail "3: a change of Safe with code beside it was made"
elif [[ "$out" != *"code.rs"* ]]; then
    fail "3: the refusal does not name the code: $out"
fi
clean

# 4. The model alone, with code beside it, changes no check.
swap docs/formal/M.tla "x' = x" "x' = x + 1"
printf 'fn f() {}\n' >code.rs
git add -A
commit "$(plain 4)" || fail "4: a change of the model and code was refused: $out"

# 5. An amend is judged as the commit it makes, over HEAD's parent.
swap docs/formal/M.tla "x < 9" "x < 11"
git add -A
commit "$(reasoned 5)" || fail "5: a change of Safe for a reason was refused: $out"
amended="$(git rev-parse HEAD)"
printf 'fn g() {}\n' >more.rs
git add -A
if commit "$(reasoned 5)" --amend; then
    fail "5: an amend that puts code beside a change of Safe was made"
elif [[ "$out" != *"more.rs"* ]]; then
    fail "5: the refusal of the amend does not name the code: $out"
fi
clean
[[ "$(git rev-parse HEAD)" == "$amended" ]] || fail "5: HEAD moved"

# 6. An amend that takes the reason out is refused.
if commit "$(plain 5)" --amend; then
    fail "6: an amend that takes the reason out was made"
elif [[ "$out" != *"gives no reason"* ]]; then
    fail "6: the refusal of the amend does not say what the judge says: $out"
fi
[[ "$(git rev-parse HEAD)" == "$amended" ]] || fail "6: HEAD moved"

# 7. A merge is judged by the commits it brings.
git checkout -q -b side
swap docs/formal/M.tla "x < 11" "x < 12"
git add -A
commit "$(reasoned 7)" || fail "7: a change of Safe for a reason was refused: $out"
printf 'fn h() {}\n' >side.rs
git add -A
commit "$(plain 8)" || fail "7: a commit of code alone was refused: $out"
git checkout -q main
printf 'notes\n' >docs/notes.md
git add -A
commit "$(plain 9)" || fail "7: a commit of a document alone was refused: $out"
merge_message="$(printf 'chore: Merge the side\n\n%s' "$(change_id 10)")"
if ! out="$(git merge -q --no-ff -m "$merge_message" side 2>&1)"; then
    fail "7: a merge of a change of Safe and of code in two commits was refused: $out"
    git merge --abort 2>/dev/null || true
fi

# 8. A fixup commit is not judged.
swap docs/formal/M.tla "x < 12" "x < 13"
git add -A
commit "fixup! docs: Let the count reach nine" || fail "8: a fixup commit was judged: $out"

# 9. With no generator built from the tree's sources, the commit is made, and
#    the hook says it was not judged.
export FIXTURE_CODEGEN=""
swap docs/formal/M.tla "x < 13" "x < 14"
git add -A
if ! commit "$(plain 11)"; then
    fail "9: a commit was refused with no generator to judge it: $out"
elif [[ "$out" != *"formal isolation NOT judged at the commit"* ]]; then
    fail "9: the hook did not say the commit was not judged: $out"
fi

# 10. What the repository takes on trust is a list that only shrinks.
export FIXTURE_CODEGEN="$GENERATOR"
# assuming <act>...: a seams manifest that takes each act of one statechart on
# trust.
assuming() {
    local act entries=""
    for act in "$@"; do
        entries+="${entries:+, }{\"statechart\": \"a.scxml\", \"act\": \"$act\", \"reason\": \"the host does it\"}"
    done
    printf '{"v": 1, "implementations": [], "statecharts": ["a.scxml"], "assumed": [%s]}\n' "$entries" \
        >docs/formal/seams.json
    git add -A
}
assuming log
commit "$(plain 12)" || fail "10: a first list of assumptions was refused: $out"
before="$(git rev-parse HEAD)"
assuming log notify
if commit "$(reasoned 13)"; then
    fail "10: a commit that takes a premise on trust was made"
elif [[ "$out" != *"a.scxml: the act notify"* || "$out" == *"a.scxml: the act log:"* ]]; then
    fail "10: the refusal does not name the new assumption alone: $out"
fi
[[ "$(git rev-parse HEAD)" == "$before" ]] || fail "10: HEAD moved"
assuming
commit "$(plain 14)" || fail "10: a commit that takes an assumption off was refused: $out"

if (( failures )); then
    printf 'test-formal-isolation-commit: %d case(s) failed\n' "$failures" >&2
    exit 1
fi
printf 'test-formal-isolation-commit: 10 cases passed\n'
