# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The cost model a mutation-rounds job is scheduled by, and the arithmetic
# that turns it into a slice and a promise. Sourced by
# `scripts/gates/mutation-rounds.sh`; side-effect free, so that
# `mutation_corpus_fits_its_lane` can ask the same functions the gate asks.
#
# A round builds the mutant of each case and, behind the last one, the restored
# tree, which `scripts/mutate` hashes to prove that the baseline is back. A job's
# cost is `setup + cases x per-case`, where per-case is a case end to end, and both
# terms are properties of the RUNNER.
#
# Every per-case figure below was measured when the restored tree was built behind
# every case (docs/adr/0251, D2), and holds that build: the model promises more than
# a round takes until a run of today's harness is read. A casefile the page holds to
# a build after each case still costs all of it.
#
# The restore build was missing from the first version of this model, which
# priced a case as the interval from one verdict to the next. The interval
# after the LAST case is not one of those: measured on run 39948952108,
# `a_static_cpp_bytes_cross_a_param_as_their_latin1_text_ctest` held one case,
# reached its verdict 201 minutes in, and spent 124 more restoring, ending at
# 325 against a promise of 280.
#
# What is written down is the COST, not the count. The count used to be a
# constant — three ctest cases a job — chosen against a cost measured once, on
# 2026-08-25, and kept in a test rather than beside it. The tree then grew and
# nothing re-measured: on runs 39782655402 and 39948952108 (2026-10-22/23) a
# ctest job spent up to 98 minutes before its baseline and up to 176 on one
# case, so three cases were 626 minutes against 330, and every C++ casefile of
# more than one case ended `cancelled` while the arithmetic that admitted it
# still passed. A count cannot notice that its premise moved. So the cost is the
# input, the slice is derived from it and from the ceiling the workflow
# declares, and the gate compares every job's own duration with what this model
# promised it (`mutation_rounds_overran`), so a model that has fallen behind the
# tree turns a job red, by name, while the job still finishes.

# `setup per-case`, in minutes, by runner; the worst measured, rounded UP:
#
#   ctest   88  62   Measured on run 45318713297 (2026-11-24, 15 ctest jobs):
#                    `a_static_cpp_payload_bytes_are_held_within_their_bounds_
#                    ctest` spent 87.9 minutes before its baseline and three
#                    cases in 186, 62 each, and took 274 against the 170 the
#                    row before promised it; `parallel_current_state_is_atomic`
#                    read 41.4 of setup and 56.3 a case (154 against 125). The
#                    setup is the heaviest closure a ctest casefile selects,
#                    `static_datamodel_generated_cpp_test`, as it was below.
#                    It was 35 45 before that, measured as follows.
#                    The round builds only the closure of the executables its
#                    tests run (`scripts/mutate`, 2026-10-24). The first
#                    measurement of that, on run 40054201618, read 84 and 69
#                    minutes of setup and 55 and 47 a case: but the closure was
#                    then empty on a configured-only tree (ctest leaves a test's
#                    command out until its executable exists), so the first
#                    build was the whole tree and this row priced that.
#                    `7b9b4b5b5b` reads the registered commands from
#                    CTestTestfile.cmake instead, and the job log now says
#                    "the first build covers N build output(s) and their
#                    closure". Measured on the sweep of 2026-10-26 (run
#                    40406006492, 25 ctest jobs): setup (job start to baseline)
#                    between 6 and 32 minutes, a case (mutant build and run,
#                    then the restore build) between 3 and 44. Both worst
#                    figures are one job, `a_static_cpp_record_bytes_field_is_
#                    held_within_its_bound_ctest`: setup 32, two cases in
#                    88 minutes. That is the heaviest target a ctest casefile
#                    selects, `static_datamodel_generated_cpp_test`.
#   *       20  29   On run 50388659146 (2026-12-18) `a_build_without_an_
#                    arms_feature_refuses_its_tag` took 76 minutes against the
#                    65 that 17 24 promised it, setup 19.5 (job start to
#                    baseline) and two cases in 56.5, 28.3 each. Its oracle
#                    is `sce-forge-conformance`, whose build script runs the
#                    generator in process, so each case rebuilds `sce-build`
#                    twice, as the build script's dependency and as the
#                    tests'. It was 17 24 before that, as follows.
#                    On run 45318713297 (2026-11-24) `a_static_rust_record_
#                    string_field_is_held_within_its_bound_rust` took 63
#                    minutes against the 55 it was promised, setup 15.3 and two
#                    cases in 47, 23.9 each; the worst cargo setup of that
#                    run was 16.2, `a_group_key_follows_only_what_the_log_
#                    names_rust`. It was 15 20 before that, as follows.
#                    The setup is unchanged. A case is 20: on run 44911860395
#                    (2026-11-21) `a_c11_slot_holds_the_done_data_a_machine_
#                    writes` took 109 minutes against the 100 that 17 promised
#                    it, setup 13 (job start to baseline) and five cases in 96,
#                    19.2 each. Its test spawns `sce-codegen`, so each case
#                    rebuilds that binary as well as the library and the test.
#                    It was 17 before that: two cargo jobs of the
#                    sweep of 2026-10-25/26 overran the 13 this row held, both
#                    on `cargo test` of a 87- and a 163-test oracle, setup 9 and
#                    8 minutes, a case 16.1 (2 cases in 32) and 16.4 (3 in 49).
#                    The 13 came from `mutation_rounds_selection`, 21 cargo
#                    cases in 4h16m, about 12.2 each, because its cases drive
#                    whole gate scripts; an oracle that links the workspace
#                    costs more. `go`, `pytest`, `gradle` and `swift` are
#                    carried by this row; the honest cost of an unmeasured
#                    runner is the worst measured one. `swift` has no round of
#                    its own measured yet: its first is the one CI runs for
#                    `a_swift_checked_operation_reports_the_failure_the_contract_names`,
#                    and its row is replaced by what that reads.
mutation_rounds_cost() {
    case "$1" in
        ctest) printf '88 62\n' ;;
        *) printf '20 29\n' ;;
    esac
}

# The share of the ceiling a job is scheduled into. The rest is where a job
# that ran past its model is reported before the platform cancels it: a
# schedule that fills the ceiling leaves a drift no room to be reported in, and
# the model is only ever as current as its last measurement.
MUTATION_ROUNDS_BUDGET_PERCENT=85

# The `timeout-minutes:` the rounds job of workflow `$1` declares, read from
# the `rounds:` job on: the selection job above it declares its own. Prints
# nothing for a workflow it cannot read, which the gate refuses by name.
mutation_rounds_ceiling() {
    [[ -r "$1" ]] || return 0
    awk '$0 == "  rounds:" { inside = 1 }
         inside && $1 == "timeout-minutes:" { print $2; exit }' "$1"
}

# The minutes of ceiling `$1` a job is scheduled into.
mutation_rounds_budget() {
    printf '%s\n' "$(( $1 * MUTATION_ROUNDS_BUDGET_PERCENT / 100 ))"
}

# How many `$1` cases one job may hold under ceiling `$2`: what the budget
# leaves after setup, divided by one case. Zero means no slice fits, which the
# gate refuses before it schedules anything.
mutation_rounds_cases_per_job() {
    local setup per_case budget
    read -r setup per_case <<<"$(mutation_rounds_cost "$1")"
    budget="$(mutation_rounds_budget "$2")"
    if (( budget <= setup )); then
        printf '0\n'
        return
    fi
    printf '%s\n' "$(( (budget - setup) / per_case ))"
}

# The minutes the model promises a job of a `$1` casefile holding `$2` cases,
# run as one of `$3` shards: setup and the largest slice. `scripts/mutate
# --shard` spreads the remainder over the leading shards, so the largest is the
# ceiling of the division.
mutation_rounds_promise() {
    local setup per_case shards="${3:-1}"
    read -r setup per_case <<<"$(mutation_rounds_cost "$1")"
    (( shards >= 1 )) || shards=1
    printf '%s\n' "$(( setup + ($2 + shards - 1) / shards * per_case ))"
}

# Whether a job that started at epoch second `$1` and ends at `$2` ran past
# `$3` promised minutes. Prints the minutes it took, rounded UP so that a job
# is never read as inside a promise it overran by seconds; returns 0 when it
# overran and 1 when it did not.
mutation_rounds_overran() {
    local took="$(( ($2 - $1 + 59) / 60 ))"
    printf '%s\n' "$took"
    (( took > $3 ))
}
