#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# A commit is asked the gates its submission would be, over what it will hold (pre-commit Stage 6,
# submission_gates.py --staged). Every case is a commit git makes through the real hook, in a repository
# made here, with the runner, the gate library and the registry of this checkout and two gates of its own:
#
#   words   its trigger is `words/**`; it refuses a tracked text of `words/` that says "forbidden"
#   listed  its trigger is every path and what it reads is `lists/`; it refuses a file of that directory
#           that lists/INDEX does not name, and a name there that is no file
#
#   1. a staged text a gate refuses refuses the commit
#   2. and the refusal names the gate and holds its words, the file and its line among them
#   3. a text no gate refuses is committed, each gate asked in the checkout, which is what is staged
#   4. a file no gate reads is committed and asks none, though a trigger of one is every path
#   5. a file removed is a change to the gate that read it
#   6. a repair nobody staged does not let the commit through
#   7. a fault nobody staged does not refuse it: the gates are asked over a copy of the index
#   8. and the copy is gone when the commit is made
#   9. a file nobody added is not what the commit holds, where a staged one says it is there
#  10. nor is it held against the commit
#  11. `git commit <path>` is judged by what it commits, and not by what else is staged
#  12. `git commit --all` is judged by what it stages
#  13. a gate that cannot run here says so, with its words, and the commit is made
#  14. a registry that cannot be read is said, and the commit is made
#  15. a submission_gates.py from before the mode is not asked
#
# How the gates asked are timed, stopped and told apart is one body with what a push asks
# (test-prepush-gates.sh, 48 to 63); which are chosen is the registry's self-test's.
#
# `cargo` and `rustc` are stand-ins on PATH: the runner asks their versions, and nothing here compiles.
#
# Usage: tools/git-hooks/test-submission-gates-staged.sh   (no network, no build; a few seconds)

set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"

WORK="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$WORK"' EXIT

# Nothing of the caller's git invocation reaches the repository made here: run
# from a hook, these would point every command below at the caller's index.
unset GIT_DIR GIT_INDEX_FILE GIT_WORK_TREE GIT_OBJECT_DIRECTORY \
      GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL
export HOME="$WORK/home" TMPDIR="$WORK/tmp"
mkdir -p "$HOME" "$TMPDIR" "$WORK/bin" "$WORK/hooks"
for tool in cargo rustc; do
    printf '#!/usr/bin/env bash\necho "%s 0.0.0 (a stand-in)"\n' "$tool" >"$WORK/bin/$tool"
    chmod +x "$WORK/bin/$tool"
done
export PATH="$WORK/bin:$PATH"
printf '# One extended regex per line.\nSYNTHETIC_TERM_NO_FIXTURE_CARRIES\n' >"$WORK/terms.txt"
export SCE_RESTRICTED_TERMS="$WORK/terms.txt"
# Where each gate says that it was asked, and in which tree.
export STAGED_TEST_LOG="$WORK/asked"

REPO="$WORK/repo"
mkdir -p "$REPO/scripts/gates" "$REPO/tools" "$REPO/words" "$REPO/lists"
cp "$ROOT/scripts/gate" "$REPO/scripts/"
cp -R "$ROOT/scripts/lib" "$REPO/scripts/"
cp "$ROOT/scripts/gates/lib.sh" "$REPO/scripts/gates/"
cp -R "$ROOT/tools/git-hooks" "$REPO/tools/"
# The releases the runner reads before it runs any gate.
cp "$ROOT/rust-toolchain.toml" "$REPO/"
mkdir -p "$REPO/backends/go/forge-runtime"
cp "$ROOT/backends/go/forge-runtime/go.mod" "$REPO/backends/go/forge-runtime/"
printf '[land]\nderive = []\n' >"$REPO/bx.toml"
rm -- "$REPO"/tools/git-hooks/gates/*.py
# The hook git runs: this checkout's, and no other of its directory, whose judges of a message have
# tests of their own.
cat >"$WORK/hooks/pre-commit" <<SH
#!/usr/bin/env bash
exec bash "$REPO/tools/git-hooks/pre-commit"
SH
chmod +x "$WORK/hooks/pre-commit"

# entry <slug> <trigger> <a line more, or nothing>
entry() {
    cat >"$REPO/tools/git-hooks/gates/$1.py" <<PY
{
    "local": ["$2"],
    "summary": "a gate of the fixture",
    "cost_s": 1,
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    "at_submission": {"warm_s": 1, "why": "of the fixture"},
    ${3:-}
}
PY
}
entry words 'words/**'
entry listed '**' '"inputs": ["lists/", "lists/**"],'
# gate <slug>   writes its script, whose body is on standard input
#
# What the script sources is the gate library of the repository made here, so that line is put together:
# written out it would read as this file's own, naming a lib.sh beside it, to whoever reads the `source`
# lines of the scripts git tracks (sourced_scripts_are_tracked).
gate() {
    {
        printf '#!/usr/bin/env bash\n%s "$(dirname "${BASH_SOURCE[0]}")/lib.sh"\n' source
        cat
    } >"$REPO/scripts/gates/$1.sh"
}
gate words <<'SH'
printf 'words %s\n' "$PWD" >>"$STAGED_TEST_LOG"
[[ -z "${STAGED_TEST_NO_TOOL:-}" ]] || sce_gate_cannot_run "the tool it asks is not here"
if git grep -n forbidden -- 'words/*.txt'; then
    sce_gate_fail "a text says the forbidden word"
fi
SH
gate listed <<'SH'
printf 'listed %s\n' "$PWD" >>"$STAGED_TEST_LOG"
there="$(find lists -name '*.txt' | LC_ALL=C sort)"
[[ "$there" == "$(cat lists/INDEX)" ]] \
    || sce_gate_fail "lists/INDEX names $(cat lists/INDEX), and there is $there"
SH
chmod +x "$REPO"/scripts/gates/*.sh
printf 'a text\n' >"$REPO/words/a.txt"
printf 'one\n' >"$REPO/lists/one.txt"
printf 'two\n' >"$REPO/lists/two.txt"
printf 'lists/one.txt\nlists/two.txt\n' >"$REPO/lists/INDEX"
printf 'README\n' >"$REPO/README.md"

cd "$REPO"
git init -q -b main
email="$(bash -c 'source "$1"; printf "%s" "${SCE_ALLOWED_IDENT_EMAILS[0]}"' _ tools/git-hooks/ident-gate.sh)"
git config user.name "sce fixture"
git config user.email "$email"
git add -A
git commit -q -m "fixture"
BASE="$(git rev-parse HEAD)"
git config core.hooksPath "$WORK/hooks"

fails=0
pass() { printf 'PASS %s\n' "$1"; }
fail() {
    printf 'FAIL %s: %s; the hook said:\n' "$1" "$2"
    sed 's/^/      /' "$WORK/hook.out"
    fails=$((fails + 1))
}
# committed <name> <want: made|refused> <the gates asked, by name> <a pattern it says, or -> [git commit's words...]
#
# Commits, compares what became of it, and leaves the repository as it was before the case.
committed() {
    local name="$1" want="$2" want_asked="$3" says="$4" got=made asked
    shift 4
    : >"$STAGED_TEST_LOG"
    git commit -q -m "a commit of the fixture" "$@" >"$WORK/hook.out" 2>&1 || got=refused
    if [[ "$got" == made ]] && [[ "$(git rev-parse HEAD)" == "$BASE" ]]; then
        got="made, and HEAD did not move"
    fi
    asked="$(cut -d ' ' -f 1 "$STAGED_TEST_LOG" | LC_ALL=C sort | tr '\n' ' ')"
    asked="${asked% }"
    if [[ "$got" != "$want" ]]; then
        fail "$name" "the commit was $got, want $want"
    elif [[ "$asked" != "$want_asked" ]]; then
        fail "$name" "it asked [$asked], want [$want_asked]"
    elif [[ "$says" != - ]] && ! grep -q -e "$says" "$WORK/hook.out"; then
        fail "$name" "it did not say '$says'"
    else
        pass "$name"
    fi
    git reset -q --hard "$BASE"
    git clean -fdq
}
# In which trees the gates of the last case ran, each once.
asked_in() { cut -d ' ' -f 2- "$STAGED_TEST_LOG" | LC_ALL=C sort -u; }

printf 'a line\nthe forbidden word\n' >words/a.txt
git add words/a.txt
committed "1 a staged text a gate refuses refuses the commit" refused "words" \
    'not committed: words refuses what is staged'
if grep -q '^words/a\.txt:2:the forbidden word$' "$WORK/hook.out" \
    && grep -q 'a text says the forbidden word' "$WORK/hook.out" \
    && grep -q 'Stage 6 (the gates a submission asks) FAILED' "$WORK/hook.out"; then
    pass "2 and the refusal holds the gate's words"
else
    fail "2 and the refusal holds the gate's words" "they are not all there"
fi

printf 'another text\n' >words/a.txt
printf 'one, again\n' >lists/one.txt
git add words lists
committed "3 a text no gate refuses is committed" made "listed words" ' words .* passed$'
[[ "$(asked_in)" == "$REPO" ]] \
    || fail "3 a text no gate refuses is committed" "the gates ran in [$(asked_in)], want the checkout"

printf 'README, again\n' >README.md
git add README.md
committed "4 a file no gate reads is committed and asks none" made "" \
    'no gate asked as an item is submitted reads any of the 1 staged path'

git rm -q lists/two.txt
committed "5 a file removed is a change to the gate that read it" refused "listed" \
    'not committed: listed refuses'

printf 'the forbidden word\n' >words/a.txt
git add words/a.txt
printf 'a repair\n' >words/a.txt
committed "6 a repair nobody staged does not let the commit through" refused "words" \
    'over a copy of the index'

printf 'another text\n' >words/a.txt
git add words/a.txt
printf 'the forbidden word\n' >words/a.txt
committed "7 a fault nobody staged does not refuse the commit" made "words" \
    'over a copy of the index'
copy="$(asked_in)"
if [[ "$copy" == "$TMPDIR"/sce-staged-* && ! -e "$copy" && -z "$(ls -A "$TMPDIR")" ]]; then
    pass "8 and the copy is gone"
else
    fail "8 and the copy is gone" "the gate ran in [$copy], and $TMPDIR holds [$(ls -A "$TMPDIR")]"
fi

printf 'lists/one.txt\nlists/three.txt\nlists/two.txt\n' >lists/INDEX
printf 'three\n' >lists/three.txt
git add lists/INDEX
committed "9 a file nobody added is not what the commit holds" refused "listed" \
    'not committed: listed refuses'

printf 'one, again\n' >lists/one.txt
printf 'three\n' >lists/three.txt
git add lists/one.txt
committed "10 nor is it held against the commit" made "listed" 'over a copy of the index'

printf 'the forbidden word\n' >words/a.txt
printf 'one, again\n' >lists/one.txt
git add words lists
committed "11 git commit <path> is judged by what it commits" made "listed" \
    'for the 1 staged path' -- lists/one.txt

printf 'the forbidden word\n' >words/a.txt
committed "12 git commit --all is judged by what it stages" refused "words" \
    'not committed: words refuses' --all

printf 'the forbidden word\n' >words/a.txt
git add words
STAGED_TEST_NO_TOOL=1 committed "13 a gate that cannot run says so and the commit is made" made "words" \
    ' words .* could not run here, left to the push that submits it$'
grep -q 'the tool it asks is not here' "$WORK/hook.out" \
    || fail "13 a gate that cannot run says so and the commit is made" "its words are not there"

printf '{\n' >tools/git-hooks/gates/words.py
printf 'the forbidden word\n' >words/a.txt
git add words
committed "14 a registry that cannot be read is said and the commit is made" made "" \
    'the gates a submission asks gave no answer (status 3)'

printf 'raise SystemExit(1)\n' >tools/git-hooks/submission_gates.py
printf 'the forbidden word\n' >words/a.txt
git add words
committed "15 a submission_gates.py from before the mode is not asked" made "" \
    'has no --staged mode'

if (( fails )); then
    printf 'submission gates at the commit: %d case(s) failed\n' "$fails" >&2
    exit 1
fi
echo "submission gates at the commit: 15 cases pass"
