#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: mutation-rounds.yml
#
# The half of a mutation round that `mutation-cases` cannot answer.
#
# `mutation-cases` asks whether every case still finds an unambiguous anchor
# and still changes the tree. It says so in its own header: it does not build
# and does not run a test, so it reports "applies" and never "CAUGHT". Two
# ways a case stops being evidence are invisible to it, and both need a
# build:
#
#   * the mutated tree no longer COMPILES, so the round is INCONCLUSIVE and
#     the case proves nothing while reading as present; and
#   * the suite no longer turns red, so the mutation SURVIVES and the clause
#     it was written to defend is defended by nothing.
#
# `parallel_microstep_owns_exit_and_entry.cases` was in the first class for a
# day, recorded in the debt registry as CAUGHT 1/1, and surfaced only because
# somebody went back and ran it by hand. Between two commits, nobody does.
#
# ── What it runs, and why not everything ──────────────────────────
#
# A round is a rebuild and a test run per case, so the corpus cannot be run
# on every push. What decides the subset is the casefiles' own
# `mutation_targets` declaration, read through `scripts/mutate --targets` —
# never a second list here. That is the same rule `mutation-cases` follows
# for its trigger, and for the same reason: a list restating the union would
# be free to drift the moment a case names a new file. A casefile whose
# declared target is in the push's change set gets a full round; the rest are
# left to `mutation-cases`.
#
# Measured on a warm tree (2026-08-15, this machine):
#
#     datamodel_type_is_read_from_the_value.cases  5 cargo cases   139s
#     c11_datamodel_reader.cases                   3 ctest cases   237s
#
# Warm is the honest basis here: this gate depends on `workspace-tests` and
# `cpp-suite`, so the baseline build a round would otherwise pay for has
# already happened by the time it runs.
#
# ── Without a change set ──────────────────────────────────────────
#
# `scripts/gate --all` and a by-hand invocation pass no change set, so this
# derives one the way the push hook derives its own: the branch against
# `origin/HEAD`, plus whatever is uncommitted. A gate whose by-hand result
# can differ from its in-hook result is not one you can check with before
# pushing, and that is the property `scripts/gate` already states about the
# toolchain it pins.
#
# Only when no range resolves at all does the corpus run whole — the same
# answer `tools/git-hooks/pre-push` gives for the same condition, and for the
# same reason: an unknown range is not an empty one. `SCE_MUTATION_ROUNDS`
# names an explicit subset, or `all` for the whole corpus deliberately.
#
# Running the corpus unconditionally was the first shape of this gate, and it
# was wrong in a way worth recording: it made the one number the registry
# keeps about a gate — `cost_s`, which decides run order — describe a mode
# almost nobody runs, and it put an hour into the path a developer reaches
# for when a push range is merely unusual. A gate expensive enough to be
# turned off protects nothing.
#
# What this gate does NOT catch, stated rather than discovered later: a case
# can stop being evidence because the TEST that caught it was weakened, with
# its target untouched. The change set cannot see that — a casefile declares
# a test selector, not the sources behind it — so such a case keeps its last
# verdict until the corpus is run whole.
#
# This gate runs in CI, not in the push hook (`ci_only` in
# `gate_registry.py`). It was in the hook first, and the number is why it
# moved: 877s on the first push whose change set reached its casefiles,
# against 4s on a push that reached none. A push whose length swings by a
# quarter of an hour on what the author happened to edit is one that gets
# bypassed. The cost of that trade, stated rather than discovered: a red
# arrives one round later, and `--no-verify` no longer has anything to skip
# here because there is nothing here to skip.
#
# `scripts/gate mutation-rounds` still runs it by hand, and the lane calls
# exactly that, so both judge the corpus by one set of rules.
#
# ── Two gates over one corpus ─────────────────────────────────────
#
# A gate runs in one image (ADR 0145, D4), and a round needs its runner's
# toolchain: a Swift round the swift image's, every other round the host
# image's. So the corpus is run by two gates, `mutation-rounds` in the host
# image and `mutation-swift` in the swift image, and this script is
# both: `scripts/gates/mutation-swift.sh` sources it with the family
# `swift` as its argument, and run as itself it is the host's. Each chooses as
# below and runs the rounds of its own image, and the lane routes each matrix
# entry to the gate of its runner.
MUTATION_ROUNDS_FAMILY="${1:-host}"

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

CORPUS="sce-build/tests/mutations"

mapfile -t CASEFILES < <(git ls-files "$CORPUS/*.cases")
if (( ${#CASEFILES[@]} == 0 )); then
    sce_gate_fail "found no casefile under $CORPUS — the sweep is not reaching the corpus"
fi

# Every casefile's declaration, read once through the harness that owns the
# casefile vocabulary. `runner` says whether a round needs a configured CMake
# tree; `target` and `oracle` lines are what the change set is intersected
# against.
#
# Both kinds, because a verdict has two sides and either one going stale
# retires it. `target` is the subject — the source a case breaks on purpose.
# `oracle` is the test that noticed, plus the casefile itself, which decides
# which edit is applied and where.
#
# The second side was missing, and the shape of the loss is the one this gate
# exists to stop. Measured 2026-08-17 on this corpus: a change to
# `sce-repository-tests/tests/mutation_rounds_selection.rs` — the file holding every
# assertion that makes those ten cases CAUGHT — selected 0 of 30 casefiles, and
# so did a change to the casefile itself. Weaken the test and its cases keep
# reporting the verdict they last earned, until somebody runs the corpus whole.
# 19 of the 30 casefiles were exposed that way; the other 11 were covered only
# by the accident that their cases mutate their own test file, which put it in
# `mutation_targets` for an unrelated reason.
#
# `needs` is the third key and the one this gate ACTS on rather than
# intersects: a service the round's suite talks to, which somebody has to have
# started. Measured 2026-08-21/22, and this is what its absence cost:
# `send_namelist_reaches_the_form.cases` drives `--test send_namelist_over_http`,
# whose harness refuses without the W3C fixture server on :8080. Nothing in
# this path started one, so the round reported `baseline is not green (1
# failing)` — a true sentence about a socket, phrased as a defect in the tree —
# on every CI run the casefile ever had, from the round that wrote it onwards.
# Every other consumer of that suite provisions it: `workspace-tests` and
# `w3c-go` call `sce_gate_http_fixture_server`, `rust-workspace-tests.yml` and
# `w3c-tests.yml` start their own, and the C11 ctest entries declare
# `FIXTURES_REQUIRED w3c_c_http_server`.
declare -A RUNNER_OF=()
declare -A TARGETS_OF=()
declare -A NEEDS_OF=()
declare -A CASES_OF=()
# The suite a casefile studies, in one line: two casefiles of one line have one
# baseline build, which is what a job of several casefiles shares.
declare -A SUITE_OF=()
# The bound a casefile gives one test binary, where it gives one.
declare -A TIMEOUT_OF=()
# `env` is the fourth key a casefile declares that this gate ACTS on: a
# `mutation_env RUSTUP_TOOLCHAIN=<toolchain>` is a toolchain the round needs, and
# the gate requires it below, before the round. It is a declared toolchain
# (`[platform.linux.tools.rust-nightly]` in bx.toml carries Miri and rust-src
# for the rounds that run under Miri or a sanitizer), which a build machine has
# before this gate is placed there; the round itself puts it on PATH and checks
# that Miri is in it when the casefile declares `mutation_under_miri`.
declare -A ENV_OF=()
# The whole corpus is declared by ONE call. It used to be one call per casefile,
# 169 of them on 2026-10-01 at about half a second each, and this gate runs once
# per push and several times over inside the test that holds it. `--declares`
# given several casefiles prints each block under a `casefile<TAB>path` line,
# which is what the first arm below reads.
#
# A casefile whose declaration cannot be read stops that call, and with it this
# gate, naming the casefile in the last lines it printed: passing over it would
# be the silent coverage loss the gate exists to remove.
if (( ${#CASEFILES[@]} )); then
    if ! declared="$(scripts/mutate --declares "${CASEFILES[@]}" 2>&1)"; then
        sce_gate_fail "could not read the declarations of the corpus; the last lines scripts/mutate printed:
$(tail -n 20 <<<"$declared")
A casefile whose declaration cannot be read is one this gate cannot decide
about, and passing over it would be the silent coverage loss the gate exists
to remove."
    fi
    casefile=""
    while IFS=$'\t' read -r key value; do
        case "$key" in
            casefile) casefile="$value" ;;
            runner) RUNNER_OF["$casefile"]="$value" ;;
            suite) SUITE_OF["$casefile"]="$value" ;;
            timeout) TIMEOUT_OF["$casefile"]="$value" ;;
            target|oracle) TARGETS_OF["$casefile"]+="$value"$'\n' ;;
            needs) NEEDS_OF["$casefile"]+="$value"$'\n' ;;
            env) ENV_OF["$casefile"]+="$value"$'\n' ;;
            cases) CASES_OF["$casefile"]="$value" ;;
        esac
    done <<<"$declared"
fi

# ── How many jobs one casefile is worth ───────────────────────────
#
# A round is a rebuild and a test run PER CASE, so a casefile's cost is its
# case count times what one case costs on the lane's runner — and the second
# factor is not a constant across casefiles, it is a property of the RUNNER.
# That was the missing arithmetic. `mutation-rounds.yml` gave every casefile
# one job with a 330-minute ceiling and the only thing guarding it counted
# cases, so a ctest casefile and a cargo casefile of the same size were
# treated as the same weight.
#
# Measured on dispatch 32803356117 (2026-08-25), one job per casefile on
# `ubuntu-latest`, with the durations GitHub recorded:
#
#     host_processor_declaration     16 cargo cases     73 min   finished
#     error_cascade_is_bounded_ctest 16 ctest cases   >330 min   cancelled
#
# Same count. EIGHT of that dispatch's twenty-four rounds ran to the ceiling
# and were `cancelled` — neither green nor red, 44 hours of machine time that
# said nothing about any case. The expensive ones are expensive because a
# mutation lands in a header the whole tree includes, so ctest rebuilds nearly
# everything for every case: the worst single-case job measured 96 minutes
# (`parallel_microstep_owns_exit_and_entry`, 1 case), and the per-case
# marginal from the completed jobs sits between 35 and 60.
#
# So the case count is turned into a JOB count here, and the casefile stops
# being the unit that has to fit. How many cases one job may hold is derived
# from what each runner is measured to cost and from the ceiling the workflow
# declares, in `scripts/lib/mutation_rounds_cost.sh`, which states the
# measurement and why it is the cost and not the count that is written down.
source scripts/lib/mutation_rounds_cost.sh
MUTATION_ROUNDS_WORKFLOW=.github/workflows/mutation-rounds.yml
MUTATION_ROUNDS_CEILING="$(mutation_rounds_ceiling "$MUTATION_ROUNDS_WORKFLOW")"

# Every runner the corpus uses can fit one case in a job. Called in this shell,
# not a command substitution, so that a refusal ends the gate.
#
# When it fires, no slice size can help: the remedy is to make one case cheaper
# (what a case rebuilds, what setup builds), not to raise the ceiling, which
# would only move the cancellation later.
mutation_rounds_model_holds() {
    local runner setup per_case
    [[ "$MUTATION_ROUNDS_CEILING" =~ ^[0-9]+$ ]] || sce_gate_fail "no \`timeout-minutes:\` under the \`rounds:\` job of
.github/workflows/mutation-rounds.yml, so no job can be sized against it"
    for runner in $(printf '%s\n' "${RUNNER_OF[@]}" | sort -u); do
        if (( $(mutation_rounds_cases_per_job "$runner" "$MUTATION_ROUNDS_CEILING") < 1 )); then
            read -r setup per_case <<<"$(mutation_rounds_cost "$runner")"
            sce_gate_fail "one \`$runner\` case is measured at $setup + $per_case minutes, past the
$(mutation_rounds_budget "$MUTATION_ROUNDS_CEILING") a job is scheduled into ($MUTATION_ROUNDS_BUDGET_PERCENT% of the lane's $MUTATION_ROUNDS_CEILING): no slice
fits. Make one case cheaper; raising the ceiling only moves the cancellation."
        fi
    done
}

# What this job was promised against what it took, once its round is done.
#
# A job holds a slice of one casefile or several casefiles of one suite whole, so
# its cases are what the casefiles given here declare, over the shards.
#
# The lane notes when the job started (`SCE_MUTATION_JOB_STARTED`, epoch
# seconds); a run by hand has no such moment and is not judged. A job past its
# promise is red even when every case was caught: the model it was scheduled by
# no longer describes the tree, and the next job of the same shape is the one
# that reaches the ceiling and says nothing.
#
# Returns 1 rather than failing the gate, so that the round's own verdict is
# still printed after it.
mutation_rounds_budget_check() {
    local started="${SCE_MUTATION_JOB_STARTED:-}" runner shards casefile cases=0
    local promised took
    if [[ ! "$started" =~ ^[0-9]+$ ]]; then
        sce_gate_step "job duration not judged: SCE_MUTATION_JOB_STARTED is not set (the lane sets it)"
        return 0
    fi
    runner="${RUNNER_OF[$1]}"
    for casefile in "$@"; do
        cases=$(( cases + ${CASES_OF[$casefile]:-0} ))
    done
    shards="${SCE_MUTATION_SHARD:-1/1}"
    shards="${shards#*/}"
    [[ "$shards" =~ ^[0-9]+$ ]] || shards=1
    promised="$(mutation_rounds_promise "$runner" "$cases" "$shards")"
    if took="$(mutation_rounds_overran "$started" "$(date +%s)" "$promised")"; then
        sce_gate_error "this job took $took minutes; the cost model promised $promised for it.
The \`$runner\` row of mutation_rounds_cost (scripts/lib/mutation_rounds_cost.sh)
no longer describes the tree, and the next job of this shape is the one that
reaches the lane's ceiling and is cancelled. Re-measure that runner's setup and
per-case minutes and write them there."
        return 1
    fi
    sce_gate_step "this job took $took of the $promised minutes its model promised"
}

# Ceiling division: a casefile of 16 ctest cases is 16 jobs at one case a job.
# `scripts/mutate --shard` spreads the remainder over the leading shards, so
# the jobs differ by at most one case.
mutation_rounds_shards_for() {
    local cases="$1" per_job
    per_job="$(mutation_rounds_cases_per_job "$2" "$MUTATION_ROUNDS_CEILING")"
    if (( cases <= 0 )); then
        printf '1\n'
        return
    fi
    printf '%s\n' "$(( (cases + per_job - 1) / per_job ))"
}

# Whether the changed path `$2` is of what the tree `$1` is made of (see the
# selection below for why these paths).
mutation_rounds_moves_tree() {
    local tree="$1" changed="$2"
    case "$changed" in
        "tools/codegen/trees/$tree.toml" | Cargo.lock | stdlib/* | tools/codegen/templates/*) return 0 ;;
        sce-build/tests/*) ;;
        sce-build/*) return 0 ;;
    esac
    case "$changed" in
        *.scxml | */deploy.yaml | deploy.yaml) return 0 ;;
    esac
    return 1
}

# Whether the change set (`CHANGED`) moves the `<tree>:<path>` target `$1`; false
# for a target that is a path. The answer is one of the tree and the change set,
# so a tree is asked about once, however many casefiles mutate a file of it, and
# a path outside every tree is not asked about at all.
declare -A TREE_MOVED=()
mutation_rounds_moves_tree_target() {
    local target="$1" tree changed
    [[ "$target" =~ ^([a-z0-9][a-z0-9-]*):. ]] || return 1
    tree="${BASH_REMATCH[1]}"
    if [[ -z "${TREE_MOVED[$tree]:-}" ]]; then
        TREE_MOVED[$tree]=no
        if [[ -f "tools/codegen/trees/$tree.toml" ]]; then
            for changed in ${CHANGED[@]+"${CHANGED[@]}"}; do
                if mutation_rounds_moves_tree "$tree" "$changed"; then
                    TREE_MOVED[$tree]=yes
                    break
                fi
            done
        fi
    fi
    [[ "${TREE_MOVED[$tree]}" == yes ]]
}

# ── Choose the casefiles to run ───────────────────────────────────
SELECTED=()
reason=""

if [[ "${SCE_MUTATION_ROUNDS:-}" == "all" ]]; then
    reason="SCE_MUTATION_ROUNDS=all — the whole corpus"
    SELECTED=("${CASEFILES[@]}")
elif [[ -n "${SCE_MUTATION_ROUNDS:-}" ]]; then
    reason="named by SCE_MUTATION_ROUNDS"
    IFS=',' read -r -a SELECTED <<<"$SCE_MUTATION_ROUNDS"
    for casefile in "${SELECTED[@]}"; do
        [[ -n "${RUNNER_OF[$casefile]:-}" ]] \
            || sce_gate_fail "SCE_MUTATION_ROUNDS names $casefile, which is not a tracked casefile under $CORPUS"
    done
else
    CHANGED=()
    if [[ -n "${SCE_GATE_CHANGED_FILE:-}" && -f "${SCE_GATE_CHANGED_FILE}" ]]; then
        reason="declared target in the push's change set"
        mapfile -t CHANGED < <(sort -u "$SCE_GATE_CHANGED_FILE")
    # A landing runs in a build machine's checkout, whose refs say nothing
    # about the push it judges, so it derives no range from them; the plan
    # hands its unit the push's ranges (`commits: ["CHANGES"]` in the
    # registry), and a landing planned without them (`--all`) has no known
    # set. Measured 2026-11-20: a landing unit that derived one took that
    # checkout's upstream, a51553493c, and chose 578 casefiles where the push
    # chose 14.
    elif sce_gate_landing; then
        reason="a landing handed no change set — the whole corpus"
        SELECTED=("${CASEFILES[@]}")
    # `@{upstream}` first and `origin/HEAD` only as a fallback, because the
    # tracking ref is the one that is actually configured: measured on this
    # repository, `origin/HEAD` is not a symbolic ref at all, so a derivation
    # that asked for it first fell straight through to "no resolvable range"
    # and ran the whole corpus — the expensive answer, reached by a lookup
    # that was simply wrong.
    elif base="$(git merge-base HEAD '@{upstream}' 2>/dev/null || git merge-base HEAD origin/HEAD 2>/dev/null)" \
         && [[ -n "$base" ]]; then
        reason="declared target changed since $(git rev-parse --short "$base")"
        mapfile -t CHANGED < <(
            # Both paths of a file that moved: a casefile names the one it left.
            { git diff --name-only --no-renames "$base" HEAD
              git status --porcelain --short --no-renames | cut -c4-; } | sort -u
        )
    else
        # No range resolves — pre-push answers this condition by running
        # every gate, and the honest answer here is the same shape: an
        # unknown range is not an empty one.
        reason="no resolvable range — the whole corpus"
        SELECTED=("${CASEFILES[@]}")
    fi

    if (( ${#SELECTED[@]} == 0 )); then
        # The change set is paths and a casefile's declaration is paths, so
        # the intersection is exact rather than glob-matched: both sides are
        # repository-relative and written by the same tooling.
        #
        # One declaration is not a path: `<tree>:<path>`, a file of a tree the
        # checkout does not commit (docs/adr/0097), which no change set holds.
        # While the tree was committed, a change that moved the file put it in
        # the change set; now what moves it is a change to what the tree is
        # made of, so that is what reaches it: the tree's manifest, the
        # generator and what it compiles in (`sce-build/` outside its tests,
        # the templates, the standard library, `Cargo.lock`), and any
        # statechart or deploy file, since which documents a generation reads
        # is known only by running it. Wider than the file, never narrower: an
        # unknown is not an empty set.
        #
        # A target is LOOKED UP in the change set, not compared with each path of
        # it: every target against every path was 15 to 42 seconds of the hosted
        # selection on a push that reached 265 to 394 of the 626 casefiles (runs
        # 51551296033 to 51775087451), where reading every declaration took 4 to 6.
        declare -A IS_CHANGED=()
        for changed in ${CHANGED[@]+"${CHANGED[@]}"}; do
            [[ -z "$changed" ]] || IS_CHANGED["$changed"]=1
        done
        for casefile in "${CASEFILES[@]}"; do
            while IFS= read -r target; do
                [[ -n "$target" ]] || continue
                if [[ -n "${IS_CHANGED["$target"]:-}" ]] \
                    || mutation_rounds_moves_tree_target "$target"; then
                    SELECTED+=("$casefile")
                    break
                fi
            done <<<"${TARGETS_OF[$casefile]:-}"
        done
    fi
fi

# The count is printed whatever it is, including zero. A gate that says
# nothing when it did nothing is indistinguishable from one that passed, and
# this one legitimately has nothing to do on most pushes.
sce_gate_step "${#SELECTED[@]} of ${#CASEFILES[@]} casefile(s) to run — $reason"

# `SCE_MUTATION_ROUNDS_DRY_RUN=1` prints the selection and stops.
#
# It exists so the choosing can be tested without the running: what this gate
# decides is which casefiles a change set reaches, and a test that had to
# execute the rounds to observe that decision would take an hour to assert a
# property that is settled in milliseconds. The rounds themselves are
# `scripts/mutate`'s, and `mutation_case_liveness.rs` already covers its half.
#
# Ahead of the ctest precondition below, because selecting is not running.
# The workflow asks this dry run which casefiles a push reaches and configures
# CMake when one of them needs it — so a dry run that refused for the want of
# that tree refused precisely when the answer was "yes, configure one", and
# the job went red for having been asked. Measured on the first push to touch
# a C11 template: `c11_datamodel_reader.cases` was selected and the selection
# step exited 3 before printing it.
#
# Each line carries the runner beside the casefile, in its second column, for
# the same reason the count is printed at all: the caller has to act on it,
# and the only alternative is to derive it a second time. That second
# derivation existed, in the lane's own shell, and it was wrong on every push
# that needed it: `scripts/mutate --declares "$f" | grep -qx "runner\tctest"`
# under `set -o pipefail` returns the *writer's* status, and `grep -q` exits
# at the first match, so the writer takes SIGPIPE and the pipeline reports
# 141. Measured 20/20 on this repository — not a race. The lane skipped its
# CMake step and the rounds then refused for the tree it had just declined to
# build, which is how the five ctest casefiles — `ai_loop_history_cpp`,
# `c11_datamodel_reader` and the three `parallel_*` — went 34 commits without
# a single CI round, `parallel_microstep_owns_exit_and_entry` among them: the
# very case whose silent INCONCLUSIVE this gate was written to catch.
#
# A third column carries how many JOBS the casefile is worth, for the same
# reason the runner is the second: the lane has to act on it and the only
# alternative is a second derivation. It is the shard count from
# `mutation_rounds_cases_per_job` above, and the workflow expands one matrix
# entry per shard from it.
#
# The next three columns are what lets the lane give one job several casefiles:
# how many cases this one holds, how many a job of its runner may, and the suite
# they are judged by. Casefiles of one suite share the build before their first
# case, which was 36% of the lane's minutes (docs/adr/0251, D1). A casefile that
# bounds its test binaries itself has a cost of its own, a bound for the baseline
# and one a case (`a_declared_bound_fits_the_job_it_is_scheduled_into`), so it
# is its own suite here and has its job alone.
#
# The last two are what the cost model asks for: the minutes before the first case
# and the minutes of one. A night is planned by minutes, and by these where the
# page does not say what the casefile took last (scripts/lib/mutation_page.py).
#
# The model is held first: a shard count derived from a runner whose single
# case does not fit would schedule jobs that can only be cancelled.
mutation_rounds_model_holds
if [[ -n "${SCE_MUTATION_ROUNDS_DRY_RUN:-}" ]]; then
    for casefile in ${SELECTED[@]+"${SELECTED[@]}"}; do
        suite="${SUITE_OF[$casefile]}"
        [[ -z "${TIMEOUT_OF[$casefile]:-}" ]] || suite="$casefile"
        read -r setup per_case <<<"$(mutation_rounds_cost "${RUNNER_OF[$casefile]}")"
        printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$casefile" "${RUNNER_OF[$casefile]}" \
            "$(mutation_rounds_shards_for "${CASES_OF[$casefile]:-0}" "${RUNNER_OF[$casefile]}")" \
            "${CASES_OF[$casefile]:-0}" \
            "$(mutation_rounds_cases_per_job "${RUNNER_OF[$casefile]}" "$MUTATION_ROUNDS_CEILING")" \
            "$suite" "$setup" "$per_case"
    done
    sce_gate_judged "a dry run: the ${#SELECTED[@]} casefile(s) selected are named on stdout, and none was run"
fi

# ── The rounds this gate's image runs ─────────────────────────────
#
# The selection above is the corpus's, and each casefile's rounds run in the
# image its runner's toolchain is in: `swift` in the swift image, every other
# runner in the host image ("Two gates over one corpus" above). A dry run named
# every selected casefile whatever its image, since selecting is not running
# and the lane routes each to its gate by its runner; a run keeps its own
# image's share and names the rest, which the other gate runs. A casefile named
# by SCE_MUTATION_ROUNDS that this gate's image cannot run is refused rather
# than passed over: the caller asked for a verdict this run cannot give.
mutation_rounds_family_of() {
    if [[ "$1" == swift ]]; then printf 'swift\n'; else printf 'host\n'; fi
}
mutation_rounds_gate_of() {
    if [[ "$1" == swift ]]; then printf 'mutation-swift\n'; else printf 'mutation-rounds\n'; fi
}
OWN=()
OTHER=()
for casefile in ${SELECTED[@]+"${SELECTED[@]}"}; do
    if [[ "$(mutation_rounds_family_of "${RUNNER_OF[$casefile]}")" == "$MUTATION_ROUNDS_FAMILY" ]]; then
        OWN+=("$casefile")
    else
        OTHER+=("$casefile")
    fi
done
if (( ${#OTHER[@]} > 0 )); then
    other_gate="$(mutation_rounds_gate_of "$(mutation_rounds_family_of "${RUNNER_OF[${OTHER[0]}]}")")"
    if [[ -n "${SCE_MUTATION_ROUNDS:-}" && "$SCE_MUTATION_ROUNDS" != all ]]; then
        sce_gate_fail "SCE_MUTATION_ROUNDS names ${OTHER[*]}, whose rounds run in another image than this gate's ($MUTATION_ROUNDS_FAMILY).
Run them with SCE_MUTATION_ROUNDS=${OTHER[0]} scripts/gate $other_gate."
    fi
    sce_gate_step "${#OTHER[@]} selected casefile(s) run in another image, by $other_gate: ${OTHER[*]}"
fi
SELECTED=(${OWN[@]+"${OWN[@]}"})

# ── Refuse rather than skip what this machine cannot run ──────────
#
# A ctest round selects from a configured CMake tree. Without one there is
# nothing to select and nothing to build, and the two available answers are
# not equivalent: passing over those casefiles would report green for having
# examined nothing, while failing would blame the author's tree for a
# missing tool. Exit 3 is the third answer this repository already has a name
# for — the gate's own inputs are absent, so nothing is claimed.
#
# `cpp-suite` learned the same thing on a build machine without the mesh
# transport SDKs, where it reported FAILED for what was never its tree's
# fault.
#
# Two parties prepare the tree rather than refusing. A run in an image
# (SCE_GATE_CONTAINER, set by `gate_in_container` in scripts/gate) always
# does: the tree has to be configured with the image's compilers, and nothing
# outside the image can do that, so the lane's job no longer configures one
# and a tree its cache restored is configured again here. A landing does when
# no tree is there: it is a judgment nobody iterates on, and a refusal there
# would send back as not measured every item that reaches a ctest casefile, on
# every build machine whose checkout was never configured. Both run the one
# recipe, so the tree judged in either place is the same tree.
needs_ctest=()
for casefile in ${SELECTED[@]+"${SELECTED[@]}"}; do
    [[ "${RUNNER_OF[$casefile]}" == "ctest" ]] && needs_ctest+=("$casefile")
done
if (( ${#needs_ctest[@]} > 0 )); then
    if [[ -n "${SCE_GATE_CONTAINER:-}" ]] \
        || { [[ ! -f build/CMakeCache.txt ]] && sce_gate_landing; }; then
        sce_gate_step "configuring build/ for ${#needs_ctest[@]} ctest casefile(s) (scripts/prepare_ctest_tree.sh)"
        bash scripts/prepare_ctest_tree.sh \
            || sce_gate_fail "scripts/prepare_ctest_tree.sh could not configure build/ for the ctest casefiles: ${needs_ctest[*]}"
    elif [[ ! -f build/CMakeCache.txt ]]; then
        sce_gate_cannot_run "no configured CMake tree at build/, and ${#needs_ctest[@]} selected casefile(s) declare a ctest selector: ${needs_ctest[*]}
Prepare one with scripts/prepare_ctest_tree.sh — the same script a run in the
image runs, so the tree judged here is the tree judged there — or run only the
cargo casefiles with SCE_MUTATION_ROUNDS."
    fi
fi

if (( ${#SELECTED[@]} == 0 )); then
    sce_gate_judged "no declared mutation target changed; the anchors are checked by mutation-cases"
fi

# The rev-pinned validator the citation suites need, which a round whose oracle
# is one of them runs (`gate_registry_contract` is the oracle of several
# casefiles). In an image it is put in the image's home; elsewhere the machine
# has it. The Swift rounds' oracles are Swift packages, which need none.
if [[ "$MUTATION_ROUNDS_FAMILY" == host ]]; then
    sce_gate_provide_mnemosyne_pin
fi

# ── Run them ──────────────────────────────────────────────────────
#
# `scripts/mutate` exits 0 only when every case was CAUGHT, and owns its own
# restore through an EXIT trap, so a failing round leaves the tree as it
# found it. Every round is run before the verdict rather than stopping at the
# first failure: a gate that stops early has not measured the rest, and the
# author would fix one and rediscover the next on the following push.
#
# A round that declared a service runs inside it, and only that round does. The
# scope is per-casefile rather than per-gate because holding :8080 is not free:
# the ctest rounds beside these bring up their own listener on the same port —
# the C11 entries through the `w3c_c_http_server` CMake fixture, the C++ W3C
# runner by binding it directly — and both fail to start against one already
# held. `sce_gate_with_http_fixture_server` starts it, runs the round, and
# stops it before the loop's next turn.
#
# `SCE_MUTATION_SHARD` names one slice of one casefile, which is what a lane
# job is handed. It is deliberately NOT derived here from the shard count
# above: the count says how many jobs exist and the lane's matrix says which
# one this is, and a gate that guessed its own index would answer for a
# different slice than the one it was scheduled as. Absent — every by-hand
# invocation — a round covers the whole casefile, which is `1/1`.
#
# It applies to the whole selection because a lane job carries either one slice of
# one casefile or several casefiles whole, which is `1/1`; naming any other shard
# alongside a wider selection would run the same slice number of several files,
# which is never what a caller means.
shard_args=()
if [[ -n "${SCE_MUTATION_SHARD:-}" && "$SCE_MUTATION_SHARD" != 1/1 ]]; then
    if (( ${#SELECTED[@]} != 1 )); then
        sce_gate_fail "SCE_MUTATION_SHARD=$SCE_MUTATION_SHARD names a slice, but ${#SELECTED[@]} casefile(s) are selected.
A shard is one slice of ONE casefile: a lane job that holds several holds each
whole. Name the casefile too, with SCE_MUTATION_ROUNDS."
    fi
    shard_args=(--shard "$SCE_MUTATION_SHARD")
fi

# What a lane's page is told of a round (docs/adr/0251, D3): its place in the job,
# its casefile, the status it ended with and when it began. The first round of a job
# is counted from the job's start, so the build before its first case is in its
# minutes and in no other's. A round that could not run, that a signal ended or that
# left its tree has no verdict: what it said was said of no tree the page names. Of
# one whose last build was not the baseline's, the products that differed go with
# it, and it is judged with a build after each case from then on (D2).
mutation_rounds_tell() {
    local place="$1" casefile="$2" status="$3" began="$4" left="$5" verdict=red opened=()
    [[ -n "${SCE_MUTATION_VERDICTS:-}" ]] || return 0
    if (( status == 0 )); then
        verdict=green
    elif (( status == 3 || status == 4 || status > 128 )); then
        verdict=none
    fi
    if (( place == 0 )) && [[ "${SCE_MUTATION_JOB_STARTED:-}" =~ ^[0-9]+$ ]]; then
        began="$SCE_MUTATION_JOB_STARTED"
        opened=(--opened)
    fi
    python3 scripts/lib/mutation_page.py verdict --into "$SCE_MUTATION_VERDICTS" \
        --casefile "$casefile" --verdict "$verdict" --cases "${CASES_OF[$casefile]:-0}" \
        --shard "${SCE_MUTATION_SHARD:-1/1}" --seconds "$(( $(date +%s) - began ))" \
        --left "$left" ${opened[@]+"${opened[@]}"}
}

# A red casefile stops itself and not the next, but for two ends: a round that
# could not put its tree back (`mutation_stop_round`, status 4), and one a signal
# ended before it could. Every casefile behind either would be judged on that
# tree, so none is begun, and each is named as having no verdict.
#
# `SCE_MUTATION_BUILD_AFTER_EACH` names the casefiles, of those selected, that the
# lane's page holds to a build after each case, comma-separated.
failed=()
unbegun=()
export SCE_MUTATION_PRODUCTS_LEFT
SCE_MUTATION_PRODUCTS_LEFT="$(mktemp)"
sce_gate_on_exit "rm -f '$SCE_MUTATION_PRODUCTS_LEFT'"
for place in "${!SELECTED[@]}"; do
    casefile="${SELECTED[$place]}"
    sce_gate_step "round: $casefile${SCE_MUTATION_SHARD:+ (shard $SCE_MUTATION_SHARD)}"
    # Through `sce_gate_tested`, so a case that did not turn red ends the gate
    # with the round of that one case (`scripts/mutate --case`).
    round_args=(${shard_args[@]+"${shard_args[@]}"})
    if [[ ",${SCE_MUTATION_BUILD_AFTER_EACH:-}," == *",$casefile,"* ]]; then
        sce_gate_step "a build after each case: something was left built after the last one of an earlier round"
        round_args+=(--build-after-each-case)
    fi
    round=(sce_gate_tested -- scripts/mutate ${round_args[@]+"${round_args[@]}"} "$casefile")
    # A toolchain the casefile declared is required here, where the job knows
    # what it was handed: absent, the gate ends as "could not run" (a hosted
    # runner installs it), never as a red the casefile did not earn. The round
    # finds it again by the same place and refuses a host that lacks it. A
    # casefile that declares none costs nothing.
    toolchain=""
    while IFS= read -r pair; do
        if [[ "$pair" == RUSTUP_TOOLCHAIN=* ]]; then
            toolchain="${pair#RUSTUP_TOOLCHAIN=}"
        fi
    done <<<"${ENV_OF[$casefile]:-}"
    if [[ -n "$toolchain" ]]; then
        sce_gate_step "toolchain: $toolchain (declared by $casefile)"
        sce_gate_require_rust "$toolchain"
    fi
    if [[ "${NEEDS_OF[$casefile]:-}" == *"http-fixture"* ]]; then
        round=(sce_gate_with_http_fixture_server "${round[@]}")
    fi
    status=0
    began="$(date +%s)"
    : >"$SCE_MUTATION_PRODUCTS_LEFT"
    "${round[@]}" || status=$?
    mutation_rounds_tell "$place" "$casefile" "$status" "$began" "$(<"$SCE_MUTATION_PRODUCTS_LEFT")"
    if (( status != 0 )); then
        failed+=("$casefile")
    fi
    if (( status == 4 || status > 128 )); then
        unbegun=("${SELECTED[@]:place + 1}")
        break
    fi
done

# The promise is per job, and what the lane selected for this one is the job.
over_budget=0
mutation_rounds_budget_check "${SELECTED[@]}" || over_budget=1

if (( ${#unbegun[@]} > 0 )); then
    sce_gate_error "${#unbegun[@]} casefile(s) have no verdict: ${failed[*]: -1} did not put back
the tree it began from, so nothing was judged on it: ${unbegun[*]}"
fi

if (( ${#failed[@]} > 0 )); then
    sce_gate_fail "${#failed[@]} casefile(s) no longer prove what they claim: ${failed[*]}
Read the verdict above for which case and which kind. INCONCLUSIVE means the
mutated tree stopped compiling or the mutation reached nothing the tests
build — re-aim the case at a site that is still compiled into them. SURVIVED
means the suite no longer turns red, which is a finding about the suite, not
about the case: the clause that case defends is currently defended by nothing."
fi
(( over_budget == 0 )) || exit 1

sce_gate_step "${#SELECTED[@]} casefile(s) still turn their suites red"
