#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: formal-models.yml
#
# The TLA+ models of docs/formal under TLC, as docs/formal/models.json declares
# them (docs/adr/0115, D5): every configuration explored whole, its count of
# distinct states as recorded, and every part of a protocol taken out in turn,
# where TLC must find the violation the manifest names.
#
# The judge is `sce-codegen formal models` (docs/adr/0146), the command a
# consumer runs on its own manifest; this repository runs it the same way, and
# also on the fixture shaped like a consumer
# (sce-build/tests/fixtures/formal_consumer), so a path the judge assumes of this
# repository fails here first (D6). The judge's own checks are its unit tests,
# which the Rust lanes run. The fixture of the judge of theorems
# (sce-build/tests/fixtures/formal_theorems, docs/adr/0179) is judged here as a
# models manifest, its runs under TLC; its theorem is proved by TLAPS in the gate
# formal-theorems (scripts/gates/formal-theorems.sh). The fixture of Houdini
# (sce-build/tests/fixtures/formal_houdini, docs/adr/0156, D9) is judged here
# whole: its runs under TLC and its candidates under Apalache, whose largest
# inductive subset must be the one it records.
#
# This repository's manifest is judged with `--units runs`: its runs under TLC
# and its inductive runs under Apalache. Its symbolic runs (docs/adr/0156, D17)
# are the gate formal-symbolic's (scripts/gates/formal-symbolic.sh), since each
# costs what the SMT solver takes at its bound, not what its run's count of
# states says: measured 2026-12-04, Apalache took about 95 minutes on one of
# them, and mixed into this gate's parts of 75 minutes one part held two of them
# and never ended. The TLC search of each run a symbolic run names stays here,
# and holds the depth that bounds it to the one TLC finds. The fixtures are
# judged whole; they name no symbolic run.
#
# Runs in the host image. The pinned Java runtime, TLC and Apalache are fetched
# by `sce-codegen formal install` below and admitted by their digests, or found
# in the image's home; the judge itself never fetches, and never runs the JDK the
# image carries for the Kotlin lanes (Apalache is built for Java 21). Apalache
# checks the inductive invariants a manifest states (docs/adr/0115, D3), and
# gives TLC the standard modules `Apalache` and `Variants` a model extends.
# Without the pinned runtime, TLC or Apalache, or where one runs out of the
# memory the judge gives it, the judge judged nothing and the gate could not
# run (`sce_gate_judge_ran` in lib.sh), which is no verdict about the models.
#
# The gate also judges docs/formal/quantities.json with
# `sce-codegen formal quantities` (docs/adr/0119, D4): each JANI model of a
# document, the second encoding Storm reads, held to the TLA+ module of the same
# document, its state graph to TLC's and every recorded run of the module to a
# path of it. Storm is installed as the others are; the system libraries its
# package asks for are the host image's.
#
# The gate also runs the tests of sce-build that a `#[ignore]` keeps out
# of the Rust lanes because they run the pinned Java, TLC and Apalache, by
# the names the gate's `ignored_tests` gives (scripts/lib/ignored_tests.sh,
# at the end). The two that need TLAPS are formal-theorems'.
#
# WHAT A LANE KEEPS (docs/adr/0250). On its own this gate makes every run and
# reads no other's answer. The hosted lane runs it in one of three other ways:
#
#   * to PLAN, with SCE_FORMAL_MODELS_KEPT a directory of the checkout and no
#     SCE_FORMAL_MODELS_PART: each run of docs/formal/models.json the store
#     (`store/`) answers is judged from the output kept there, and the units
#     that ask for one it does not are shared out into parts (`plan/`). TLC is
#     started for the few runs whose graph is read and no other: a graph is not
#     kept.
#   * as a PART, SCE_FORMAL_MODELS_PART its number: the units of
#     `plan/part-<number>` are judged, and each run made for them that ended in
#     an answer is left as a record (`made/`).
#   * for the FIXTURES, SCE_FORMAL_MODELS_PART the word `fixtures` and no
#     directory: everything beside the runs of docs/formal/models.json, whose
#     answers are not kept.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# `target/debug/sce-codegen` is built by `codegen-build`, which the registry
# names as this gate's dependency.
#
# How the gate runs, as the header says: whole, plan, part or fixtures.
KEPT="${SCE_FORMAL_MODELS_KEPT:-}"
PART="${SCE_FORMAL_MODELS_PART:-}"
if [[ -z "$KEPT" ]]; then
    case "$PART" in
        "") MODE=whole ;;
        fixtures) MODE=fixtures ;;
        *) sce_gate_fail "SCE_FORMAL_MODELS_PART names part $PART and SCE_FORMAL_MODELS_KEPT no directory its plan is in" ;;
    esac
elif [[ -z "$PART" ]]; then
    MODE=plan
else
    [[ -f "$KEPT/plan/part-$PART" ]] || sce_gate_fail "there is no part $PART in $KEPT/plan"
    MODE=part
fi

for tool in java tlc apalache storm; do
    install=0
    target/debug/sce-codegen formal install --tool "$tool" || install=$?
    case "$install" in
        0) ;;
        15) sce_gate_cannot_run "the pinned $tool could not be fetched or admitted" ;;
        *) sce_gate_fail "sce-codegen formal install --tool $tool ended $install" ;;
    esac
done

# The processors this unit was given (`sce_build_jobs`: a build machine's
# grant, `BX_GRANT_CORES`, before anything the machine reads of itself), each
# run of TLC given them one after another. Never TLC's `auto`, which is every
# processor of the machine whatever the unit was granted: a unit granted one
# core ran so on 2026-11-27 and did not end within the hour.
WORKERS="$(sce_build_jobs)"

judge() {
    sce_gate_part "$1" models_are_as_declared "$@"
}
models_are_as_declared() {
    local status=0
    target/debug/sce-codegen formal models --workers "$WORKERS" --manifest "$@" || status=$?
    sce_gate_judge_ran "$status" "not the pinned Java runtime, TLC or Apalache: sce-codegen formal install"
    (( status == 0 )) || sce_gate_fail "a model is not as $1 declares it"
}

# The properties judge (docs/adr/0115, D15) on the fixture of one machine: the
# properties that hold, judged and written with the digests of what was judged,
# then read back from that record; a guarantee in each form broken on purpose,
# which must be found; a vacuous guarantee and an assumption about the machine
# itself, which must be refused by name; a wait that only a behaviour ending
# at the most events leaves unended, which holds within that bound, and the
# same wait searched with more, which is violated; a wait for an event that
# keeps coming, vacuous where arrivals are counted and holding of the whole
# space where the environment waits for the machine to settle, and a machine
# that never settles again under that assumption, which is violated; the
# scenario of each violation and witness, held to the one committed beside
# the runs each lane recorded of it;
# a machine written against a feature model judged as the variant each
# exploration names, the guarantee holding of one variant and violated by the
# other;
# and two guarantees judged over each alteration of the machine, one of which
# no alteration breaks; a refinement of a promise module that holds, the
# same refinement of a machine that opens unpaid, violated with the scenario
# of its run, and a mapping no step changes, which must be found vacuous
# (docs/adr/0156, D6); a uint32 counter that counts past TLC's integers, the
# step past them withheld and never read as a failure, which holds within the
# bound integer-range and ends every macrostep (docs/adr/0156, D17); a record,
# a union and an optional value, built, read and written in place, whose
# integer beside them stays in its bound and whose statements never fail
# (docs/adr/0156, D17); an enum value and a list of union values sent as the
# fields of an event whose schema names their documents by other aliases,
# each one kind by its document (docs/adr/0156, D17); a delayed send to the
# internal queue, which a cancel
# removes and which may come before an event the external queue holds, and the
# same send to the external queue, which never can (docs/adr/0156, D17); a
# send whose delay is computed from the turn's instant, which comes due
# against that instant and never before it (docs/adr/0172, D3); a send whose
# delay is a count the deployment supplies joined to its unit, tested as a
# time through Values.tla under each deployment, so a value module TLC cannot
# parse, or one that reads that delay as no time, fails here (docs/adr/0156,
# D17); a machine whose log lines join texts with the record its deployment
# supplies, each a step that changes nothing and fails only where an operand
# does, none of which fails (docs/adr/0156, D17, amended 2026-12-09); a
# machine whose algorithms read constants the build folds and write a
# record's text field, whose record starts with its list empty, and which
# sends a list of records of a schema another alias names (docs/adr/0156,
# D17). `$1`
# the properties, `$2` the exploration, `$3` the status the judge must end
# with, and each further argument a line its report must hold; flags for the
# judge are PROPERTIES_FLAGS.
#
# One worker: with more, the violation TLC reports first of a level is the one
# whichever worker reached first, so its run, and the scenario written of it,
# would be one of several. The fixture's spaces are a few hundred states.
#
# Each pair is a part of the gate of its own (`judge_properties`). Where what a
# judgement writes is what the next reads, the judgements are one part, each made
# by `properties_are_judged`, which ends that part where it is red.
PROPERTIES=sce-build/tests/fixtures/formal_properties
PROPERTIES_FLAGS=()
judge_properties() {
    sce_gate_part "$1 $2${PROPERTIES_FLAGS[*]:+ with ${PROPERTIES_FLAGS[*]}}" properties_are_judged "$@"
}
properties_are_judged() {
    local properties="$PROPERTIES/$1" exploration="$PROPERTIES/$2" expected="$3"
    local status=0 report line
    shift 3
    # Both streams: a judge that fails writes its report on stderr and leaves
    # stdout empty (SCE_ERROR_CONTRACT.md §10.2), and a run that must fail is
    # held to what its report says.
    report="$(target/debug/sce-codegen formal properties --workers 1 \
        --properties "$properties" --exploration "$exploration" \
        ${PROPERTIES_FLAGS[@]+"${PROPERTIES_FLAGS[@]}"} 2>&1)" || status=$?
    printf '%s\n' "$report"
    sce_gate_judge_ran "$status" "not the pinned Java runtime or TLC: sce-codegen formal install"
    (( status == expected )) || sce_gate_fail "$properties ended $status, and must end $expected"
    for line in "$@"; do
        grep -qxF -- "$line" <<<"$report" \
            || sce_gate_fail "$properties: the report does not say: $line"
    done
}

turnstile_is_judged() {
    local within="holds within: the most events from outside (4) reached"
    properties_are_judged turnstile_properties.scxml turnstile_exploration.scxml 0 \
        "every macrostep ends: $within" \
        "assumed and not discharged: ENV-1" \
        "TURN-1 (<sce:always>): $within" \
        "TURN-2 (<sce:step>): $within" \
        "TURN-3 (<sce:leads-to>): $within" \
        "TURN-4 (<sce:recurs>): $within" \
        "TURN-5 (<sce:possible>): $within" \
        "every property holds as judged"
}

quantities() {
    sce_gate_part "$1" quantities_are_as_declared "$1"
}
quantities_are_as_declared() {
    local status=0
    target/debug/sce-codegen formal quantities --workers "$WORKERS" --manifest "$1" || status=$?
    sce_gate_judge_ran "$status" "not the pinned Java runtime, TLC or Storm: sce-codegen formal install"
    (( status == 0 )) || sce_gate_fail "a JANI model is not held to its TLA+ model as $1 declares it"
}

# This repository's manifest by the runs a lane keeps. The plan is shared out
# before a red of what was read is said, so the parts make what is missing beside
# it; which runs a unit lacks is not known before the one ahead of it is made, so
# what is shared out is units.
MANIFEST=docs/formal/models.json
runs_are_planned() {
    local status=0
    target/debug/sce-codegen formal models --workers "$WORKERS" --manifest "$MANIFEST" --units runs \
        --kept "$KEPT" || status=$?
    sce_gate_judge_ran "$status" "not the pinned Java runtime, TLC or Apalache: sce-codegen formal install"
    python3 scripts/lib/kept_runs.py plan --missing "$KEPT/plan/missing" --read "$KEPT/plan/read" \
        --store "$KEPT/store" --into "$KEPT/plan" || sce_gate_fail "the missing units could not be shared out"
    (( status == 0 )) || sce_gate_fail "a model is not as $MANIFEST declares it, by what is kept of its runs"
}
runs_of_the_part_are_made() {
    local status=0 kind unit
    local -a units=()
    while read -r kind unit; do
        [[ "$kind" == - ]] || sce_gate_fail "part $PART of $KEPT/plan names $kind $unit, which is no unit"
        units+=(--unit "$unit")
    done <"$KEPT/plan/part-$PART"
    (( ${#units[@]} > 0 )) || sce_gate_fail "part $PART of $KEPT/plan names no unit"
    target/debug/sce-codegen formal models --workers "$WORKERS" --manifest "$MANIFEST" "${units[@]}" \
        --kept "$KEPT" --kept-at "${SCE_KEPT_RUNS_AT:-local,none},$(date -u +%F)" || status=$?
    sce_gate_judge_ran "$status" "not the pinned Java runtime, TLC or Apalache: sce-codegen formal install"
    (( status == 0 )) || sce_gate_fail "a model of part $PART is not as $MANIFEST declares it"
}

case "$MODE" in
    whole) judge docs/formal/models.json --units runs ;;
    plan) sce_gate_part "$MANIFEST by what is kept of its runs" runs_are_planned ;;
    part) sce_gate_part "part $PART of $MANIFEST" runs_of_the_part_are_made ;;
    fixtures) ;;
esac
# Each scenario written into `$1` is the one committed, and each committed one
# was written: a scenario TLC no longer gives, or gives otherwise, moves the
# runs every lane recorded of it (docs/adr/0115, D15).
scenarios_are_committed() {
    local written="$1" committed="$PROPERTIES/scenarios" file
    for file in "$written"/*.scenario.json; do
        [[ -e "$file" ]] || sce_gate_fail "the judge wrote no scenario into $written"
        cmp -s "$file" "$committed/$(basename "$file")" \
            || sce_gate_fail "$committed/$(basename "$file") is not the scenario TLC gives: write it again with --scenarios $committed and replay it on every lane"
    done
    for file in "$committed"/*.scenario.json; do
        [[ -e "$file" ]] || continue
        [[ -e "$written/$(basename "$file")" ]] \
            || sce_gate_fail "$file is a scenario TLC no longer gives"
    done
}

# The paths of one machine's model chosen as its tests (docs/adr/0156, D16),
# with one worker so each is a shortest path and the same on every machine:
# every row of the transition table a goal, a path to each that no path
# chosen before takes, and a row no path within the exploration takes named
# with the bound that cut it. `$1` the properties, `$2` the exploration, `$3`
# the directory the suite is written into, and each further argument a line
# the report must hold.
paths_are_chosen() {
    local properties="$PROPERTIES/$1" exploration="$PROPERTIES/$2" suite="$3"
    local status=0 report line
    shift 3
    report="$(target/debug/sce-codegen formal paths \
        --properties "$properties" --exploration "$exploration" --suite "$suite")" || status=$?
    printf '%s\n' "$report"
    sce_gate_judge_ran "$status" "not the pinned Java runtime or TLC: sce-codegen formal install"
    (( status == 0 )) || sce_gate_fail "the paths of $exploration ended $status, and must end 0"
    for line in "$@"; do
        grep -qxF -- "$line" <<<"$report" \
            || sce_gate_fail "the paths of $exploration: the report does not say: $line"
    done
}

# The suite written into `$1` is the one committed, path for path: a path TLC
# no longer gives, or gives otherwise, moves the runs every lane recorded of it.
paths_are_committed() {
    local written="$1" committed="$PROPERTIES/paths" file
    for file in "$written/suite.json" "$written"/*.scenario.json; do
        [[ -e "$file" ]] || sce_gate_fail "the paths chooser wrote no $(basename "$file") into $written"
        cmp -s "$file" "$committed/$(basename "$file")" \
            || sce_gate_fail "$committed/$(basename "$file") is not what the paths chooser writes: write the suite again with --suite $committed and replay it on every lane"
    done
    for file in "$committed"/*.scenario.json; do
        [[ -e "$file" ]] || continue
        [[ -e "$written/$(basename "$file")" ]] \
            || sce_gate_fail "$file is a path the chooser no longer chooses"
    done
}

# The turnstile judged with a record and its scenarios, judged again from that
# record, and its broken guarantees, whose scenarios beside the first ones are
# the committed ones.
turnstile_record_and_scenarios() {
    local recorded scenarios
    recorded="$(mktemp)"
    scenarios="$(mktemp -d)"
    sce_gate_on_exit "rm -rf '$recorded' '$scenarios'"
    PROPERTIES_FLAGS=(--record "$recorded" --scenarios "$scenarios")
    turnstile_is_judged
    PROPERTIES_FLAGS=(--recorded "$recorded")
    turnstile_is_judged
    PROPERTIES_FLAGS=(--scenarios "$scenarios")
    properties_are_judged turnstile_broken_properties.scxml turnstile_exploration.scxml 1 \
        "BROKEN-1 (<sce:always>): violated" \
        "BROKEN-2 (<sce:step>): violated" \
        "BROKEN-3 (<sce:recurs>): violated" \
        "BROKEN-4 (<sce:leads-to>): violated"
    scenarios_are_committed "$scenarios"
}

# The refinement of the turnstile that opens unpaid, and the scenario written of
# its violation.
unpaid_refinement_and_its_scenario() {
    local refined
    refined="$(mktemp -d)"
    sce_gate_on_exit "rm -rf '$refined'"
    PROPERTIES_FLAGS=(--scenarios "$refined")
    properties_are_judged turnstile_unpaid_refines_properties.scxml turnstile_unpaid_exploration.scxml 1 \
        "REF-UNPAID-1 (<sce:refines>): violated"
    [[ -e "$refined/REF-UNPAID-1.scenario.json" ]] \
        || sce_gate_fail "the judge wrote no scenario of the refinement REF-UNPAID-1 that is violated"
}

# The turnstile's suite of paths, which is the committed one.
turnstile_paths() {
    paths_are_chosen turnstile_properties.scxml turnstile_exploration.scxml "$1" \
        "row \`locked\` 0: taken by row-locked-0, 3 steps, a shortest path to it" \
        "row \`unlocked\` 0: taken by row-unlocked-0, 5 steps, a shortest path to it" \
        "row \`unlocked\` 1: taken by row-unlocked-1, 5 steps, a shortest path to it" \
        "row \`unlocked\` 2: taken by row-unlocked-2, 5 steps, a shortest path to it" \
        "4 path(s) take 4 of 4 row(s)"
    paths_are_committed "$1"
}

if [[ "$MODE" == whole || "$MODE" == fixtures ]]; then
    judge sce-build/tests/fixtures/formal_consumer/formal/models.json
    judge sce-build/tests/fixtures/formal_theorems/formal/models.json
    judge sce-build/tests/fixtures/formal_houdini/formal/models.json
    # The imports fixture (docs/adr/0220): a service judged by its own
    # manifest, and a client of another manifest that imports it, refines it
    # and assumes it as that manifest judges it.
    judge sce-build/tests/fixtures/formal_imports/service/formal/models.json
    judge sce-build/tests/fixtures/formal_imports/consumer/formal/models.json
    sce_gate_part "the turnstile's record and scenarios" turnstile_record_and_scenarios
    judge_properties turnstile_unreachable_properties.scxml turnstile_quiet_exploration.scxml 1 \
        "every macrostep ends: holds of the whole space" \
        "UNREACH-1 (<sce:possible>): violated"
    judge_properties turnstile_vacuous_properties.scxml turnstile_exploration.scxml 1 \
        "VAC-1 (<sce:leads-to>): vacuous: it holds though \`In('unlocked')\` is replaced by true, so it passes for nothing in that part"
    judge_properties turnstile_assumes_itself_properties.scxml turnstile_exploration.scxml 1
    judge_properties turnstile_refines_properties.scxml turnstile_exploration.scxml 0 \
        "REF-1 (<sce:refines>): holds within: the most events from outside (4) reached" \
        "every property holds as judged"
    # docs/adr/0156, D17: a map gives a text by `value` and the text the
    # locker holds, both as code points, so a text written as a TLA+ string
    # never equals the promise's and the refinement fails.
    judge_properties published_values_refines_properties.scxml published_values_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0214, the amendment of 2026-12-11: the keeper's maps read what
    # it sent by a field of each kind, and its answer is the empty text
    # `value=""` gives at the start, the promise's `<<>>`: a TLA+ string there
    # ends TLC with an evaluation error before any step.
    judge_properties keeper_refines_properties.scxml keeper_exploration.scxml 0 \
        "every property holds as judged"
    sce_gate_part "the unpaid turnstile's refinement" unpaid_refinement_and_its_scenario
    judge_properties turnstile_still_refines_properties.scxml turnstile_exploration.scxml 1 \
        "STILL-1 (<sce:refines>): vacuous: it holds though \`every step of TurnstileService\` is replaced by false, so it passes for nothing in that part"
    judge_properties bounded_wait_properties.scxml bounded_wait_exploration.scxml 0 \
        "every macrostep ends: holds within: the most events from outside (2) reached" \
        "WAIT-1 (<sce:leads-to>): holds within: the most events from outside (2) reached" \
        "every property holds as judged"
    judge_properties bounded_wait_properties.scxml bounded_wait_open_exploration.scxml 1 \
        "WAIT-1 (<sce:leads-to>): violated"
    # docs/adr/0115, D15, the amendment of 2026-12-20: every fair behaviour of
    # the counted wait ends at the most events, so the bound decides each, and
    # the wait is said neither to hold nor to be vacuous: it is not judged
    # within that bound.
    judge_properties settled_wait_counted_properties.scxml settled_wait_counted_exploration.scxml 1 \
        "every macrostep ends: holds within: the most events from outside (3) reached" \
        "SW-1 (<sce:leads-to>): not judged within this bound: the bound decides every fair run: the most events from outside (3) reached; raise the bound, or, where an event is assumed to keep coming, judge it where the environment waits for the machine to settle (<sce:arrival when=\"settled\"/>), which counts no arrival"
    judge_properties settled_wait_properties.scxml settled_wait_exploration.scxml 0 \
        "every macrostep ends: holds of the whole space" \
        "the machine settles again: holds of the whole space" \
        "assumed and not discharged: <sce:arrival when=\"settled\"/>, SW-ENV-1" \
        "SW-1 (<sce:leads-to>): holds of the whole space" \
        "every property holds as judged"
    # docs/adr/0115, the amendment of 2026-12-11: a deadline no event from
    # outside cancels comes however often such events come, each as soon as
    # the machine settles; one each such event arms again may never come.
    judge_properties supply_properties.scxml supply_exploration.scxml 0 \
        "every macrostep ends: holds of the whole space" \
        "the machine settles again: holds of the whole space" \
        "assumed and not discharged: <sce:arrival when=\"settled\"/>" \
        "SUPPLY-1 (<sce:leads-to>): holds of the whole space" \
        "every property holds as judged"
    # docs/adr/0214, the amendment of 2026-12-14: a call of the host made in
    # a state passed inside a macrostep is read by called() at the
    # observation that ends it, and wherever the machine publishes the
    # cause that asks for the call, one such observation can be reached.
    judge_properties common_cause_properties.scxml common_cause_exploration.scxml 0 \
        "every macrostep ends: holds of the whole space" \
        "the machine settles again: holds of the whole space" \
        "assumed and not discharged: <sce:arrival when=\"settled\"/>" \
        "CAUSE-1 (<sce:possible>): holds of the whole space" \
        "every property holds as judged"
    judge_properties supply_rearmed_properties.scxml supply_rearmed_exploration.scxml 1 \
        "every macrostep ends: holds of the whole space" \
        "the machine settles again: holds of the whole space" \
        "SUPPLY-RE-1 (<sce:leads-to>): violated"
    judge_properties echo_properties.scxml echo_exploration.scxml 1 \
        "every macrostep ends: holds of the whole space" \
        "the machine settles again: violated" \
        "assumed and not discharged: <sce:arrival when=\"settled\"/>" \
        "ECHO-1 (<sce:always>): holds of the whole space"
    # The volley's document declares no capacity for its external queue. As
    # written, its two events at once are within the bound of the search and
    # nothing is said of a capacity; as a deployment places it (--deploy),
    # the capacity is the one the deployment's scheduler gives, a declared
    # one, which the volley passes (one event) or fits (two).
    judge_properties volley_properties.scxml volley_exploration.scxml 0 \
        "every macrostep ends: holds of the whole space" \
        "the machine settles again: holds of the whole space" \
        "VOLLEY-1 (<sce:always>): holds of the whole space" \
        "every property holds as judged"
    PROPERTIES_FLAGS=(--deploy "$PROPERTIES/volley_tight_deploy.yaml")
    judge_properties volley_properties.scxml volley_exploration.scxml 1 \
        "the queues stay within their declared capacities: violated"
    PROPERTIES_FLAGS=(--deploy "$PROPERTIES/volley_deploy.yaml")
    judge_properties volley_properties.scxml volley_exploration.scxml 0 \
        "the queues stay within their declared capacities: holds of the whole space" \
        "VOLLEY-1 (<sce:always>): holds of the whole space" \
        "every property holds as judged"
    PROPERTIES_FLAGS=()
    judge_properties door_properties.scxml door_exploration.scxml 0 \
        "DOOR-1 (<sce:always>): holds within: the most events from outside (2) reached" \
        "every property holds as judged"
    judge_properties door_properties.scxml door_alarm_exploration.scxml 1 \
        "DOOR-1 (<sce:always>): violated"
    judge_properties static_counter_properties.scxml static_counter_exploration.scxml 0 \
        "every macrostep ends: holds within: the most events from outside (3); integer-range reached" \
        "COUNT-1 (<sce:always>): holds within: the most events from outside (3); integer-range reached" \
        "every property holds as judged"
    judge_properties static_shapes_properties.scxml static_shapes_exploration.scxml 0 \
        "every macrostep ends: holds within: the most events from outside (4) reached" \
        "SHAPES-1 (<sce:always>): holds within: the most events from outside (4) reached" \
        "SHAPES-2 (<sce:always>): holds within: the most events from outside (4) reached" \
        "every property holds as judged"
    judge_properties aliased_kinds_properties.scxml aliased_kinds_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0162, D13: a desk that rounds a share once, to an even last
    # digit, judges the tie 94.995 on its target of 95 as its policy says, and
    # its twin that truncates does not.
    judge_properties decimal_target_properties.scxml decimal_target_exploration.scxml 0 \
        "every macrostep ends: holds within: the most events from outside (2) reached" \
        "TARGET-1 (<sce:always>): holds within: the most events from outside (2) reached" \
        "TARGET-2 (<sce:always>): holds within: the most events from outside (2) reached" \
        "every property holds as judged"
    judge_properties decimal_target_truncated_properties.scxml \
        decimal_target_truncated_exploration.scxml 1 \
        "TARGET-CUT-1 (<sce:always>): violated"
    # docs/adr/0163, D15, "A violation through a lift": a machine that lifts
    # the text an event carries and keeps a number of what it read, the gauge
    # by a schema and the shelf through a text codec. The build knows what
    # every text of each exploration reads as, so the run that breaks the
    # property took no choice of the model's and its verdict is violated,
    # where a run through a choice would be not judged.
    judge_properties lift_level_properties.scxml lift_level_exploration.scxml 1 \
        "LEVEL-1 (<sce:always>): violated"
    judge_properties lift_release_properties.scxml lift_release_exploration.scxml 1 \
        "RELEASE-1 (<sce:always>): violated"
    judge_properties pulse_properties.scxml pulse_exploration.scxml 0 \
        "every macrostep ends: holds within: the most events from outside (1) reached" \
        "PULSE-1 (<sce:always>): holds within: the most events from outside (1) reached" \
        "PULSE-2 (<sce:leads-to>): holds within: the most events from outside (1) reached" \
        "every property holds as judged"
    judge_properties timer_errors_properties.scxml timer_errors_exploration.scxml 0 \
        "every macrostep ends: holds of the whole space" \
        "TERR-1 (<sce:always>): holds of the whole space" \
        "TERR-2 (<sce:possible>): holds of the whole space" \
        "every property holds as judged"
    judge_properties internal_timer_properties.scxml internal_timer_exploration.scxml 0 \
        "every macrostep ends: holds of the whole space" \
        "ITIM-1 (<sce:always>): holds of the whole space" \
        "ITIM-2 (<sce:possible>): holds of the whole space" \
        "ITIM-3 (<sce:possible>): holds of the whole space" \
        "every property holds as judged"
    judge_properties internal_timer_external_properties.scxml internal_timer_external_exploration.scxml 1 \
        "ITIM-EXT-1 (<sce:always>): holds of the whole space" \
        "ITIM-EXT-2 (<sce:possible>): violated"
    judge_properties deployed_delay_properties.scxml deployed_delay_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0115, D9, the amendment of 2026-12-11: a beacon one deployment
    # turns on and another leaves off. Asked from where it is on, a lit state
    # can be reached (AG (on => EF lit)), within the values the exploration
    # names; asked from every state, the state of the deployment that leaves
    # it off reaches none, which those values may be what cut.
    judge_properties beacon_properties.scxml beacon_exploration.scxml 1 \
        "BEACON-1 (<sce:possible>): holds within: the values of \`cfg\` the exploration names (2) reached" \
        "BEACON-2 (<sce:possible>): not judged: from a reachable state no state where it holds can be reached within the values of \`cfg\` the exploration names (2), which may be what cut the way"
    # docs/adr/0115, D15, the amendment of 2026-12-12: an alarm whose
    # properties read the record its deployment supplies, which it does not
    # publish, a threshold and an enum field. Asked from where that record
    # arms it, it can ring again; it rings only where the record arms it.
    within_limits="holds within: the values of \`limits\` the exploration names (3) reached"
    judge_properties deployed_reads_properties.scxml deployed_reads_exploration.scxml 0 \
        "DREAD-1 (<sce:possible>): $within_limits" \
        "DREAD-2 (<sce:always>): $within_limits" \
        "every property holds as judged"
    judge_properties logged_joins_properties.scxml logged_joins_exploration.scxml 0 \
        "every property holds as judged"
    judge_properties held_values_properties.scxml held_values_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0115, D15: the properties of a locker read what it publishes in
    # the form its model holds each kind, so a property whose term were
    # written otherwise than the model's own would fail here.
    judge_properties published_values_text_properties.scxml published_values_exploration.scxml 0 \
        "every property holds as judged"
    judge_properties published_values_enum_properties.scxml published_values_exploration.scxml 0 \
        "every property holds as judged"
    judge_properties published_values_record_properties.scxml published_values_exploration.scxml 0 \
        "every property holds as judged"
    judge_properties published_values_optional_properties.scxml published_values_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0163, "Amendment (2026-12-27)", V5: a machine that holds a JSON
    # object of no schema, and properties that read a member of the one it
    # publishes. Told two objects alone, the report names the shapes of the
    # member that neither has, read by the machine and by the properties.
    judge_properties open_shape_properties.scxml open_shape_exploration.scxml 0 \
        "every property holds as judged"
    judge_properties open_shape_partial_properties.scxml open_shape_partial_exploration.scxml 0 \
        "member(_event.data.extra, 'due') is judged of no object where the member is null, or an object or an array: the exploration names none" \
        "member(last, 'due') is judged of no object where the member is null, or an object or an array: the exploration names none" \
        "every property holds as judged"
    # docs/adr/0194, D9: every page a person reads of a view read by pages, of
    # any project it names, is the same whatever it may not read.
    judge_properties view_pages_properties.scxml view_pages_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0194, the amendment of 2026-12-31: every page a person reads of a view
    # searched by the members of a JSON object, of any object it names, is the same
    # whatever it may not read.
    judge_properties label_desk_properties.scxml label_desk_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0162, D11: so is every page of a view that compares, orders and rounds
    # decimals, read from any price on.
    judge_properties price_desk_properties.scxml price_desk_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0214, S21: two children of one document, each started at the literals
    # its own <invoke> hands it.
    judge_properties hall_properties.scxml hall_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0261: the standard record list, a child of the library that
    # sends to its peers, is a copy in its parent's model.
    judge_properties placard_properties.scxml placard_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0261, D4: what another member of the list writes comes to the
    # copy from outside, and the placard is told it.
    judge_properties placard_peer_properties.scxml placard_peer_exploration.scxml 0 \
        "every property holds as judged"
    judge_properties placard_peer_broken_properties.scxml placard_peer_exploration.scxml 1 \
        "BROKEN-PEER-1 (<sce:always>): violated"
    # docs/adr/0086, section 15: a list of a lower count is filled from outside, and
    # the send of one holds the count that what it sends does not prove.
    judge_properties tray_properties.scxml tray_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0214, S21: a child that computes the target it answers by, which
    # it declares to be its parent, is composed as one that writes it.
    judge_properties teller_desk_properties.scxml teller_desk_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0194, A2: what a user or a license reads is the same whatever that
    # kind of principal may not read, though one of the other kind has its identity.
    judge_properties kind_desk_properties.scxml kind_desk_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0115, D16: invariants of the locker's own state, read of a
    # <data> it publishes to no one, judged apart from its guarantee.
    judge_properties published_values_invariant_properties.scxml published_values_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0115, D15: a connection of ISO 15765-2 transport, whose frames
    # come from outside with bytes in their data, whose deployment and input
    # the environment gives, and whose conditions call algorithms. Each
    # holds within the values the exploration names; the variant built with
    # its defect hands on a second request, which CANTP-1 finds.
    CANTP_WITHIN="holds within: the most events from outside (3); the data of the event \`cantp.frame\` the exploration names (8); the values of \`config\` the exploration names (2) reached"
    judge_properties cantp_properties.scxml cantp_exploration.scxml 0 \
        "every macrostep ends: $CANTP_WITHIN" \
        "CANTP-1 (<sce:always>): $CANTP_WITHIN" \
        "CANTP-2 (<sce:leads-to>): $CANTP_WITHIN" \
        "CANTP-3 (<sce:always>): $CANTP_WITHIN" \
        "CANTP-4 (<sce:leads-to>): $CANTP_WITHIN" \
        "every property holds as judged"
    judge_properties cantp_properties.scxml cantp_relay_exploration.scxml 1 \
        "CANTP-1 (<sce:always>): violated"
    # docs/adr/0156, D17: a holder of the payloads of two protocols, of at
    # most 4095 and 262140 bytes, each read by an algorithm's walk over its
    # bytes. The walk is a fold over the bytes a payload holds, so payloads
    # of two bytes are judged at either bound; a walk of a pass for each byte
    # the type allows was a recursion of TLC's as deep as the bound, and TLC
    # spent its stack on it and answered 255.
    judge_properties blob_holder_properties.scxml blob_holder_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0214: a desk that asks a ledger to reserve a seat and hands the
    # ledger's answer on to a clerk, saying it into its journal as a fact.
    # Each send out of its session is an output the observation at the end of
    # its macrostep holds, which SENDS-1 and SENDS-2 read, and the fact is one
    # more, which SENDS-3 reads; the variant built with its defect takes a
    # request without telling the ledger, which SENDS-1 finds. A verdict that
    # holds names each event the desk takes that the exploration gives none
    # of, the fact it says among them and, judged with no answer of the ledger
    # explored, the answer: an answer is never assumed not to come.
    SENDS_WITHIN="holds within: the most events from outside (3); the data of the event \`desk.request\` the exploration names (2); the data of the event \`ledger.reserved\` the exploration names (2); the events the machine takes that the exploration gives none of (\`desk.settled\`) reached"
    judge_properties sends_properties.scxml sends_exploration.scxml 0 \
        "every macrostep ends: $SENDS_WITHIN" \
        "SENDS-1 (<sce:step>): $SENDS_WITHIN" \
        "SENDS-2 (<sce:step>): $SENDS_WITHIN" \
        "SENDS-3 (<sce:step>): $SENDS_WITHIN" \
        "every property holds as judged"
    judge_properties sends_properties.scxml sends_silent_exploration.scxml 1 \
        "SENDS-1 (<sce:step>): violated"
    judge_properties sends_alone_properties.scxml sends_alone_exploration.scxml 0 \
        "ALONE-1 (<sce:always>): holds within: the most events from outside (1); the data of the event \`desk.request\` the exploration names (2); the events the machine takes that the exploration gives none of (\`desk.settled\`, \`ledger.reserved\`) reached" \
        "every property holds as judged"
    # docs/adr/0214, D2: a desk that hands a policy's answer on to a console by
    # a processor of its host's, which the exploration says the build declares.
    # Each send by it is an output sent() reads, by its target or, where it
    # names none, by the processor; the desk built with its defect takes an
    # answer without telling the console, which CONSOLE-1 finds.
    CONSOLE_WITHIN="holds within: the most events from outside (3); the data of the event \`policy.answer\` the exploration names (2); the data of the event \`desk.note\` the exploration names (1) reached"
    judge_properties console_properties.scxml console_exploration.scxml 0 \
        "every macrostep ends: $CONSOLE_WITHIN" \
        "CONSOLE-1 (<sce:step>): $CONSOLE_WITHIN" \
        "CONSOLE-2 (<sce:step>): $CONSOLE_WITHIN" \
        "CONSOLE-3 (<sce:always>): $CONSOLE_WITHIN" \
        "every property holds as judged"
    judge_properties console_properties.scxml console_silent_exploration.scxml 1 \
        "CONSOLE-1 (<sce:step>): violated"
    # docs/adr/0172, D3: a watch over a door, whose send to its internal queue
    # waits a delay computed from the turn's instant and comes due against
    # that instant: never before its time (WATCH-1), never once cancelled
    # (WATCH-2), in the instant it was asked for only where the delay was
    # nothing (WATCH-3, which would be vacuous if the search did not reach
    # it), and in the end unless the model's time ends first (WATCH-4), each
    # within the moments the exploration names. The watch built unarmed waits
    # for ever, and the one whose cancel is left out is come to after its door
    # closed.
    WATCH_WITHIN="holds within: the most events from outside (4); the moments of \`_x.now_ms\` the exploration names (4) reached"
    judge_properties watch_properties.scxml watch_exploration.scxml 0 \
        "every macrostep ends: $WATCH_WITHIN" \
        "WATCH-1 (<sce:always>): $WATCH_WITHIN" \
        "WATCH-2 (<sce:always>): $WATCH_WITHIN" \
        "WATCH-3 (<sce:always>): $WATCH_WITHIN" \
        "WATCH-4 (<sce:leads-to>): $WATCH_WITHIN" \
        "every property holds as judged"
    judge_properties watch_properties.scxml watch_unarmed_exploration.scxml 1 \
        "WATCH-4 (<sce:leads-to>): violated"
    judge_properties watch_properties.scxml watch_stale_exploration.scxml 1 \
        "WATCH-2 (<sce:always>): violated"
    # docs/adr/0214, D6 to D8: two desks and the ledger they ask, a deployment
    # of three machines, and the property no one of them states of itself: the
    # one seat has one holder at most. It is judged over the product of the
    # three, each the model it is judged alone as, wired as the deployment
    # binds them, and holds within the most events to each machine, which the
    # search reaches, and the claim each desk's exploration names; a wire
    # holds one event at most, which no run passes. The ledger built with its
    # defect grants the seat twice, which HOLDERS-1 finds in the product and
    # no machine of the three shows alone.
    judge_properties holders_properties.scxml holders_exploration.scxml 0 \
        "HOLDERS-1 (<sce:always>): holds within: the most events to \`first\` (2); the most events to \`second\` (2); the most events to \`ledger\` (2); \`first\`: the data of the event \`claim.request\` the exploration names (1); \`second\`: the data of the event \`claim.request\` the exploration names (1) reached" \
        "every property holds as judged"
    judge_properties holders_properties.scxml holders_double_exploration.scxml 1 \
        "HOLDERS-1 (<sce:always>): violated"
    # docs/adr/0214, the amendment of 2026-12-09: a server and the link it
    # imports, whose host opens the link's one instance on its own. What the
    # host posts the server comes as LinkChannel.tla says a host may post it,
    # and a frame of an instance that is closed is discarded, so the server
    # never takes a note after the close, which its environment alone would
    # give it. Without that promise TLC finds the note after the close, and
    # the run comes back as the lines of the documents, which the ignored
    # test the_run_without_discarding_stale_frames_comes_back_as_document_lines
    # of the judge of a deployment shows with the same pinned TLC.
    judge_properties listen_properties.scxml listen_exploration.scxml 0 \
        "every property holds as judged"
    # The same server over a link whose header's length counts the whole
    # frame, so that a refused header loses where the stream's frames start
    # and its refusal says the instance closes (LinkKind::refusal_closes, as
    # the link's generated pump writes `closes` and stops reading): the
    # product gives that link's instance RefusalKeepsOpen FALSE, the refusal
    # of a header is a step of the link after which it hands on nothing more
    # of the instance (LostStops), and the server still never takes a note
    # after the close.
    judge_properties listen_lost_properties.scxml listen_lost_exploration.scxml 0 \
        "every property holds as judged"
    # A property the server breaks with every promise of its link kept: it
    # never takes the close. The run TLC finds is placed in the documents
    # before TLC's account (Product::placed), its steps read from the actions
    # TLC names; a run that could not be placed would say so on that line.
    judge_properties listen_ended_properties.scxml listen_exploration.scxml 1 \
        "ENDED-1 (<sce:always>): violated" \
        "the run in the documents:"
    # docs/adr/0214, D8; docs/adr/0156, D17: a property of a deployment reads
    # the text each of two lockers publishes in the form its model holds it,
    # so a term written otherwise than the member's model writes it fails.
    judge_properties published_values_deployed_properties.scxml published_values_deployed_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0163, "Amendment (2026-12-27)", V5: the same of a member of the
    # object each of two machines publishes. The right one is told two objects
    # alone, and the shapes neither has are said of it by its name.
    judge_properties open_shape_deployed_properties.scxml open_shape_deployed_exploration.scxml 0 \
        "\`right\`: member(right.last, 'due') is judged of no object where the member is null, or an object or an array: the exploration names none" \
        "every property holds as judged"
    # docs/adr/0214, the amendment of 2026-12-14: a property of a deployment
    # reads the call of the host a member's macrostep made, which the
    # member's module gathers because the property reads it.
    judge_properties common_cause_deployed_properties.scxml common_cause_deployed_exploration.scxml 0 \
        "every property holds as judged"
    # docs/adr/0214, D9: a post and the gate it guards, each of which keeps
    # silent as long as the other does, a bell that tells the gate it was
    # checked, and the two guarantees of their deployment judged both ways,
    # which check one another. Over the product each holds within the most
    # events to the machines the search gives as many. By composition each
    # machine is judged alone by its own properties, the post's assumption
    # that no revocation comes is discharged by the gate's guarantee that it
    # sends none and the gate's by the post's, a circle, and for the bell,
    # which no discharge names a guarantee of, by its document; each guarantee
    # of the deployment then holds at every size of it within the bounds the
    # post and the gate were judged alone within. The post built with its
    # defect complains whenever it is kicked: the product finds both
    # guarantees broken, and by composition the post breaks its own guarantee
    # alone, so the gate's assumption is discharged by nothing and neither is
    # judged. With the bell left out of the members, what it sends the gate is
    # read by nothing, and neither is judged.
    GUARD_PRODUCT="holds within: the most events to \`post\` (2); the most events to \`bell\` (1) reached"
    judge_properties guard_properties.scxml guard_exploration.scxml 0 \
        "GUARD-1 (<sce:always>): $GUARD_PRODUCT" \
        "GUARD-2 (<sce:always>): $GUARD_PRODUCT" \
        "every property holds as judged"
    judge_properties guard_properties.scxml guard_hasty_exploration.scxml 1 \
        "GUARD-1 (<sce:always>): violated" \
        "GUARD-2 (<sce:always>): violated"
    GUARD_POST="the most events from outside (2); the data of the event \`post.revoke\` the exploration names (1)"
    GUARD_GATE="the most events from outside (2)"
    GUARD_COMPOSED="holds within: \`post\`: the most events from outside (2); \`post\`: the data of the event \`post.revoke\` the exploration names (1); \`gate\`: the most events from outside (2) reached"
    GUARD_POST_DISCHARGED="discharged: \`POST-ENV-1\` of \`post\` by \`GATE-1\` of \`gate\`"
    GUARD_GATE_DISCHARGED="discharged: \`GATE-ENV-1\` of \`gate\` by \`POST-1\` of \`post\`"
    GUARD_BELL_DISCHARGED="discharged: \`GATE-ENV-1\` of \`gate\` for \`bell\`, whose document sends it no event the assumption excludes"
    GUARD_RESTS="$GUARD_POST_DISCHARGED; $GUARD_GATE_DISCHARGED; $GUARD_BELL_DISCHARGED"
    judge_properties guard_properties.scxml guard_composed_exploration.scxml 0 \
        "\`post\`: every macrostep ends: holds within: $GUARD_POST reached" \
        "\`post\`: POST-1 (<sce:always>): holds within: $GUARD_POST reached" \
        "\`gate\`: every macrostep ends: holds within: $GUARD_GATE reached" \
        "\`gate\`: GATE-1 (<sce:always>): holds within: $GUARD_GATE reached" \
        "\`bell\`: every macrostep ends: holds within: the most events from outside (1) reached" \
        "$GUARD_POST_DISCHARGED" \
        "$GUARD_GATE_DISCHARGED" \
        "$GUARD_BELL_DISCHARGED" \
        "GUARD-1 (<sce:always>): $GUARD_COMPOSED" \
        "GUARD-1: holds of the deployment at every size of it, by composition: \`post\` keeps it judged alone; $GUARD_RESTS" \
        "GUARD-2 (<sce:always>): $GUARD_COMPOSED" \
        "GUARD-2: holds of the deployment at every size of it, by composition: \`gate\` keeps it judged alone; $GUARD_RESTS" \
        "every property holds as judged"
    GUARD_UNKEPT="not ${GUARD_GATE_DISCHARGED}: \`post\`: POST-1 (<sce:always>): violated"
    judge_properties guard_properties.scxml guard_composed_hasty_exploration.scxml 1 \
        "\`post\`: POST-1 (<sce:always>): violated" \
        "$GUARD_POST_DISCHARGED" \
        "$GUARD_BELL_DISCHARGED" \
        "$GUARD_UNKEPT" \
        "GUARD-1 (<sce:always>): not judged: \`post\` keeps it under what it assumes of its peers, and what it rests on does not stand: $GUARD_UNKEPT" \
        "GUARD-2 (<sce:always>): not judged: \`gate\` keeps it under what it assumes of its peers, and what it rests on does not stand: $GUARD_UNKEPT"
    GUARD_UNREAD="not discharged: \`GATE-ENV-1\` of \`gate\` for \`bell\`: the machine \`bell\` of the deployment binds \`gate\` and is no member the exploration names, so what it sends \`gate\` is read by nothing"
    judge_properties guard_properties.scxml guard_composed_pair_exploration.scxml 1 \
        "$GUARD_POST_DISCHARGED" \
        "$GUARD_GATE_DISCHARGED" \
        "$GUARD_UNREAD" \
        "GUARD-1 (<sce:always>): not judged: \`post\` keeps it under what it assumes of its peers, and what it rests on does not stand: $GUARD_UNREAD" \
        "GUARD-2 (<sce:always>): not judged: \`gate\` keeps it under what it assumes of its peers, and what it rests on does not stand: $GUARD_UNREAD"
    # docs/adr/0214, D14: the yard argued with the progress the gate assumes, that
    # a check keeps coming, which the bell guarantees it keeps sending. That
    # discharge has a third part, the wire from the bell to the gate. Where its
    # binding declares a durable receipt the wire delivers each check, and the
    # gate's assumption is discharged beside the circle of safety between the
    # post and the gate, which is no circle of progress; each guarantee of the
    # deployment then rests on the bell too, and on what the gate and the bell
    # assume and nothing discharges: that each event comes to them settled,
    # and that a ring keeps coming. Where the binding declares none the wire
    # may drop every check: the discharge does not stand, the key the binding
    # lacks named, and neither guarantee of the deployment is judged. The gate
    # and the bell are searched with their events counted by no most: counted,
    # every fair run of each would end at the most events, which decides it,
    # and neither guarantee of progress would be judged of any run
    # (docs/adr/0115, D15, the amendment of 2026-12-20).
    SETTLED="<sce:arrival when=\"settled\"/>"
    RUNG_DISCHARGED="discharged: \`GATE-ENV-2\` of \`gate\` by \`BELL-1\` of \`bell\`"
    RUNG_RESTS="$GUARD_RESTS; $RUNG_DISCHARGED; \`gate\` assumes and nothing discharges $SETTLED; \`bell\` assumes and nothing discharges $SETTLED, BELL-ENV-1"
    RUNG_COMPOSED="holds within: \`post\`: the most events from outside (2); \`post\`: the data of the event \`post.revoke\` the exploration names (1) reached"
    judge_properties guard_rung_durable_properties.scxml guard_rung_composed_exploration.scxml 0 \
        "\`bell\`: every macrostep ends: holds of the whole space" \
        "\`bell\`: BELL-1 (<sce:recurs>): holds of the whole space" \
        "\`gate\`: every macrostep ends: holds of the whole space" \
        "\`gate\`: GATE-2 (<sce:recurs>): holds of the whole space" \
        "$GUARD_POST_DISCHARGED" \
        "$GUARD_GATE_DISCHARGED" \
        "$GUARD_BELL_DISCHARGED" \
        "$RUNG_DISCHARGED" \
        "\`gate\`: assumed and not discharged: $SETTLED" \
        "\`bell\`: assumed and not discharged: $SETTLED, BELL-ENV-1" \
        "GUARD-1 (<sce:always>): $RUNG_COMPOSED" \
        "GUARD-1: holds of the deployment at every size of it, by composition: \`post\` keeps it judged alone; $RUNG_RESTS" \
        "GUARD-2 (<sce:always>): $RUNG_COMPOSED" \
        "GUARD-2: holds of the deployment at every size of it, by composition: \`gate\` keeps it judged alone; $RUNG_RESTS" \
        "every property holds as judged"
    RUNG_LOSSY="not discharged: \`GATE-ENV-2\` of \`gate\` by \`BELL-1\` of \`bell\`: the binding of \`bell\` for \`#gate\` declares no \`receipt: durable\`: a wire that may drop what it holds is owed no delivery, so that \`bell\` keeps sending an event is not that it keeps coming (docs/adr/0214, D6 and D14)"
    judge_properties guard_rung_properties.scxml guard_settled_composed_exploration.scxml 1 \
        "\`bell\`: BELL-1 (<sce:recurs>): holds of the whole space" \
        "$GUARD_POST_DISCHARGED" \
        "$GUARD_GATE_DISCHARGED" \
        "$RUNG_LOSSY" \
        "GUARD-1 (<sce:always>): not judged: \`post\` keeps it under what it assumes of its peers, and what it rests on does not stand: $RUNG_LOSSY" \
        "GUARD-2 (<sce:always>): not judged: \`gate\` keeps it under what it assumes of its peers, and what it rests on does not stand: $RUNG_LOSSY"
    # docs/adr/0214, D16: a sender that tells a receiver a first and then a
    # second, and a receiver that breaks where a second comes while no first
    # is open. By composition the receiver assumes the order it is given, that
    # a second comes only after more firsts than seconds came, and the sender
    # guarantees the order it sends in, read at each send. Where the sender's
    # binding declares the order sent and a durable receipt the wire gives
    # the receiver what was sent in that order, none lost: the discharge
    # stands and ORDER-1 holds of the deployment at every size of it. Where
    # the binding promises neither, the discharge does not stand, the keys
    # the binding lacks named, and ORDER-1 is not judged. Over the product
    # ORDER-1 holds where the wire keeps the order and is violated where it
    # may give a second first or lose a first.
    ORDER_MOST="holds within: the most events from outside (2) reached"
    ORDER_DISCHARGED="discharged: \`RECEIVER-ENV-1\` of \`receiver\` by \`SENDER-1\` of \`sender\`"
    judge_properties order_properties.scxml order_composed_exploration.scxml 0 \
        "\`sender\`: SENDER-1 (<sce:always>): $ORDER_MOST" \
        "\`receiver\`: RECEIVER-1 (<sce:always>): $ORDER_MOST" \
        "$ORDER_DISCHARGED" \
        "ORDER-1 (<sce:always>): holds within: \`sender\`: the most events from outside (2); \`receiver\`: the most events from outside (2) reached" \
        "ORDER-1: holds of the deployment at every size of it, by composition: \`receiver\` keeps it judged alone; $ORDER_DISCHARGED" \
        "every property holds as judged"
    ORDER_LOOSE="not discharged: \`RECEIVER-ENV-1\` of \`receiver\` by \`SENDER-1\` of \`sender\`: the binding of \`sender\` for \`#receiver\` declares neither \`ordering: required\` nor \`receipt: durable\`: a wire that may reorder or drop what it holds gives \`receiver\` what \`sender\` sent in another order, so the order \`sender\` sends in is not the order \`receiver\` is given (docs/adr/0214, D6 and D16)"
    judge_properties order_loose_properties.scxml order_loose_composed_exploration.scxml 1 \
        "$ORDER_LOOSE" \
        "ORDER-1 (<sce:always>): not judged: \`receiver\` keeps it under what it assumes of its peers, and what it rests on does not stand: $ORDER_LOOSE"
    judge_properties order_properties.scxml order_exploration.scxml 0 \
        "every property holds as judged"
    judge_properties order_loose_properties.scxml order_loose_exploration.scxml 1 \
        "ORDER-1 (<sce:always>): violated"
    # docs/adr/0214, D13: a keeper that lends one thing and the holder it lends
    # it to, and a guarantee of the deployment that reads both: the keeper is
    # never free while the holder holds the thing. Over the product it holds,
    # and the holder built with its defect, which hands the thing back and
    # goes on holding it, breaks it. By composition each machine is judged
    # alone by its own guarantee over the counts of what crossed its
    # interface, and the guarantee of the two follows from those at every
    # count the wires allow, which forge and repeat nothing; it holds within
    # the bounds each machine was judged alone within. The holder built with
    # its defect breaks its own guarantee alone, so the guarantee of the two
    # rests on what does not hold and is not judged.
    judge_properties lend_properties.scxml lend_exploration.scxml 0 \
        "every property holds as judged"
    judge_properties lend_properties.scxml lend_hasty_exploration.scxml 1 \
        "LEND-1 (<sce:always>): violated"
    LEND_MOST="holds within: the most events from outside (3) reached"
    judge_properties lend_properties.scxml lend_composed_exploration.scxml 0 \
        "\`keeper\`: every macrostep ends: $LEND_MOST" \
        "\`keeper\`: KEEPER-1 (<sce:always>): $LEND_MOST" \
        "\`holder\`: every macrostep ends: $LEND_MOST" \
        "\`holder\`: HOLDER-1 (<sce:always>): $LEND_MOST" \
        "LEND-1 (<sce:always>): holds within: \`keeper\`: the most events from outside (3); \`holder\`: the most events from outside (3) reached" \
        "LEND-1: holds of the deployment at every size of it, by composition: \`keeper\` keeps KEEPER-1 and \`holder\` keeps HOLDER-1 judged alone, which imply it at every count the wires allow" \
        "every property holds as judged"
    judge_properties lend_properties.scxml lend_composed_hasty_exploration.scxml 1 \
        "\`holder\`: HOLDER-1 (<sce:always>): violated" \
        "LEND-1 (<sce:always>): not judged: it rests on what does not hold: \`holder\`: HOLDER-1 (<sce:always>): violated"
    # docs/adr/0214, D6 and D8: the yard again, its post built with the defect,
    # judged for what comes of a revocation, each guarantee in a form of its
    # own over the product. That the post comes to be shut once the gate is
    # closed is progress over the wire the gate revokes it by, and a progress
    # guarantee is judged with what each binding promises and no more, which
    # the report names: it holds of the deployment whose gate declares a
    # durable receipt for the post, where that wire delivers what it holds,
    # and is violated of the one whose bindings promise none, where the wire
    # may hold or drop the revocation for ever. That the post stands again
    # and again unless the gate stays closed, that a gate closed at its
    # observation before is closed still, and that it stays possible that
    # the post stands or the gate is closed hold of both. Each holds within
    # the most events to each machine, which the search reaches; a wire holds
    # three events at most, which no run passes.
    REVOKE_WITHIN="holds within: the most events to \`post\` (3); the most events to \`gate\` (2); the most events to \`bell\` (1) reached"
    REVOKE_MEMBERS="progress is judged with: no member's interpreter is starved; each delayed send of a member comes due; the wire from \`post\` to \`gate\` is owed nothing (no \`receipt: durable\`)"
    REVOKE_BELL="the wire from \`bell\` to \`gate\` is owed nothing (no \`receipt: durable\`)"
    judge_properties guard_durable_revocation_properties.scxml guard_durable_revocation_exploration.scxml 0 \
        "$REVOKE_MEMBERS; the wire from \`gate\` to \`post\` delivers what it holds (\`receipt: durable\`); $REVOKE_BELL" \
        "GUARD-REVOKE-1 (<sce:leads-to>): $REVOKE_WITHIN" \
        "GUARD-REVOKE-2 (<sce:recurs>): $REVOKE_WITHIN" \
        "GUARD-REVOKE-3 (<sce:step>): $REVOKE_WITHIN" \
        "GUARD-REVOKE-4 (<sce:possible>): $REVOKE_WITHIN" \
        "every property holds as judged"
    judge_properties guard_revocation_properties.scxml guard_revocation_exploration.scxml 1 \
        "$REVOKE_MEMBERS; the wire from \`gate\` to \`post\` is owed nothing (no \`receipt: durable\`); $REVOKE_BELL" \
        "GUARD-REVOKE-1 (<sce:leads-to>): violated" \
        "GUARD-REVOKE-2 (<sce:recurs>): $REVOKE_WITHIN" \
        "GUARD-REVOKE-3 (<sce:step>): $REVOKE_WITHIN" \
        "GUARD-REVOKE-4 (<sce:possible>): $REVOKE_WITHIN"
    # docs/adr/0214, D5: a stock that keeps a journal and the tally that follows
    # it, a deployment of two machines. In the product each fact the stock
    # says comes to the tally off an instance of JournalService.tla, in the
    # order said, each once and none passed, so the tally reads no removal
    # before the addition it removes (SHELF-ORDER-1), which the tally judged
    # alone, given the entries in any order, does not keep; it holds within
    # the most events to each machine and the most entries the journal
    # holds, each of which the search reaches. The stock built with `phantom`
    # says a removal first, which the product finds. Neither machine voids
    # or asks for a recount unless the other does, a circle of assumptions
    # one side of which goes over the journal: SHELF-1 holds over the product
    # and, by composition, at every size of the deployment, the tally's
    # assumption of the entries it follows discharged by the stock's
    # guarantee of what it says into its journal. The stock built with `rash`
    # voids unasked: the product finds SHELF-1 broken, and by composition the
    # stock breaks its own guarantee alone, so the tally's assumption is
    # discharged by nothing and SHELF-1 is not judged.
    SHELF_PRODUCT="holds within: the most events to \`stock\` (3); the most events to \`tally\` (2); the most entries a journal holds (2); one session of the pool \`stock\`; one session of the pool \`tally\` reached"
    judge_properties shelf_order_properties.scxml shelf_exploration.scxml 0 \
        "SHELF-ORDER-1 (<sce:always>): $SHELF_PRODUCT" \
        "every property holds as judged"
    judge_properties shelf_order_properties.scxml shelf_phantom_exploration.scxml 1 \
        "SHELF-ORDER-1 (<sce:always>): violated"
    judge_properties shelf_properties.scxml shelf_exploration.scxml 0 \
        "SHELF-1 (<sce:always>): $SHELF_PRODUCT" \
        "every property holds as judged"
    judge_properties shelf_properties.scxml shelf_rash_exploration.scxml 1 \
        "SHELF-1 (<sce:always>): violated"
    SHELF_STOCK="the most events from outside (3)"
    SHELF_TALLY="the most events from outside (2); the data of the event \`shelf.added\` the exploration names (1); the data of the event \`shelf.removed\` the exploration names (1); the data of the event \`shelf.voided\` the exploration names (1)"
    SHELF_TALLY_DISCHARGED="discharged: \`TALLY-ENV-1\` of \`tally\` by \`STOCK-1\` of \`stock\`"
    SHELF_STOCK_DISCHARGED="discharged: \`STOCK-ENV-1\` of \`stock\` by \`TALLY-1\` of \`tally\`"
    judge_properties shelf_properties.scxml shelf_composed_exploration.scxml 0 \
        "\`stock\`: every macrostep ends: holds within: $SHELF_STOCK reached" \
        "\`stock\`: STOCK-1 (<sce:always>): holds within: $SHELF_STOCK reached" \
        "\`tally\`: every macrostep ends: holds within: $SHELF_TALLY reached" \
        "\`tally\`: TALLY-1 (<sce:always>): holds within: $SHELF_TALLY reached" \
        "$SHELF_TALLY_DISCHARGED" \
        "$SHELF_STOCK_DISCHARGED" \
        "SHELF-1: holds of the deployment at every size of it, by composition: \`tally\` keeps it judged alone; $SHELF_TALLY_DISCHARGED; $SHELF_STOCK_DISCHARGED" \
        "every property holds as judged"
    SHELF_UNKEPT="not ${SHELF_TALLY_DISCHARGED}: \`stock\`: STOCK-1 (<sce:always>): violated"
    judge_properties shelf_properties.scxml shelf_composed_rash_exploration.scxml 1 \
        "\`stock\`: STOCK-1 (<sce:always>): violated" \
        "$SHELF_STOCK_DISCHARGED" \
        "$SHELF_UNKEPT" \
        "SHELF-1 (<sce:always>): not judged: \`tally\` keeps it under what it assumes of its peers, and what it rests on does not stand: $SHELF_UNKEPT"
    # docs/adr/0214, D6: an asker, an answerer and a reader in one causal
    # group, a deployment of three machines. In the product each change one
    # makes in the group comes to each other member off an instance of
    # CausalGroup.tla, once and after each change its maker had delivered, so
    # the reader delivers no answer before the question it answers
    # (TALK-ORDER-1), which the reader judged alone, given the two in any
    # order, does not keep; it holds within the most events to each machine
    # and the most changes the group holds, each of which the search reaches.
    # The answerer built with `eager` answers a prompt from outside before any
    # question, and the reader breaks.
    TALK_PRODUCT="holds within: the most events to \`asker\` (2); the most events to \`answerer\` (1); the most events to \`reader\` (2); the most changes a causal group holds (2) reached"
    judge_properties talk_properties.scxml talk_exploration.scxml 0 \
        "TALK-ORDER-1 (<sce:always>): $TALK_PRODUCT" \
        "every property holds as judged"
    judge_properties talk_properties.scxml talk_eager_exploration.scxml 1 \
        "TALK-ORDER-1 (<sce:always>): violated"
    # docs/adr/0214, D17: the same three machines by composition. The reader
    # assumes the order the group gives it, that an answer comes only after
    # more questions than answers came, and keeps TALK-ORDER-1 under it. The
    # answerer guarantees it answers no more than the questions that came to
    # it, and the group gives the reader the answerer's answers in the order
    # made, each after the questions the answerer had delivered, the
    # answer's past: the reader's assumption is discharged by the answerer's
    # guarantee and, for the asker, by its document, and TALK-ORDER-1 holds
    # of the deployment at every size of it. The answerer built with `eager`
    # breaks its own guarantee alone, so that discharge does not stand and
    # TALK-ORDER-1 is not judged.
    TALK_ASKER_DISCHARGED="discharged: \`READER-ENV-1\` of \`reader\` for \`asker\`, whose document sends it no event the assumption excludes"
    TALK_ANSWERER_DISCHARGED="discharged: \`READER-ENV-1\` of \`reader\` by \`ANSWERER-1\` of \`answerer\`"
    judge_properties talk_properties.scxml talk_composed_exploration.scxml 0 \
        "\`answerer\`: ANSWERER-1 (<sce:always>): holds within: the most events from outside (1) reached" \
        "\`reader\`: READER-1 (<sce:always>): holds within: the most events from outside (2) reached" \
        "$TALK_ASKER_DISCHARGED" \
        "$TALK_ANSWERER_DISCHARGED" \
        "TALK-ORDER-1: holds of the deployment at every size of it, by composition: \`reader\` keeps it judged alone; $TALK_ASKER_DISCHARGED; $TALK_ANSWERER_DISCHARGED" \
        "every property holds as judged"
    TALK_UNKEPT="not ${TALK_ANSWERER_DISCHARGED}: \`answerer\`: ANSWERER-1 (<sce:always>): violated"
    judge_properties talk_properties.scxml talk_composed_eager_exploration.scxml 1 \
        "\`answerer\`: ANSWERER-1 (<sce:always>): violated" \
        "$TALK_ASKER_DISCHARGED" \
        "$TALK_UNKEPT" \
        "TALK-ORDER-1 (<sce:always>): not judged: \`reader\` keeps it under what it assumes of its peers, and what it rests on does not stand: $TALK_UNKEPT"
    SUITE="$(mktemp -d)"
    sce_gate_on_exit "rm -rf '$SUITE'"
    sce_gate_part "the turnstile's paths" turnstile_paths "$SUITE/turnstile"
    sce_gate_part "the turnstile's paths within one event" paths_are_chosen \
        turnstile_properties.scxml turnstile_one_exploration.scxml "$SUITE/turnstile_one" \
        "row \`locked\` 0: taken by row-locked-0, 3 steps, a shortest path to it" \
        "row \`unlocked\` 0: not reached within: the most events from outside (1) reached" \
        "row \`unlocked\` 1: not reached within: the most events from outside (1) reached" \
        "row \`unlocked\` 2: taken by row-unlocked-2, 5 steps, a shortest path to it" \
        "2 path(s) take 2 of 4 row(s)"
    sce_gate_part "the door's paths" paths_are_chosen \
        door_properties.scxml door_exploration.scxml "$SUITE/door" \
        "row \`closed\` 0: taken by row-closed-0, 3 steps, a shortest path to it" \
        "row \`opened\` 0: taken by row-opened-0, 5 steps, a shortest path to it" \
        "2 path(s) take 2 of 2 row(s)"
    sce_gate_part "the paths of the door with an alarm" paths_are_chosen \
        door_properties.scxml door_alarm_exploration.scxml "$SUITE/door_alarm" \
        "row \`closed\` 0: taken by row-closed-0, 3 steps, a shortest path to it" \
        "row \`closed\` 1: taken by row-closed-1, 3 steps, a shortest path to it" \
        "row \`opened\` 0: taken by row-opened-0, 5 steps, a shortest path to it" \
        "3 path(s) take 3 of 3 row(s)"
    quantities docs/formal/quantities.json
    PROPERTIES_FLAGS=(--coverage)
    judge_properties turnstile_coverage_properties.scxml turnstile_exploration.scxml 1 \
        "COV-1 (<sce:always>): holds within: the most events from outside (4) reached" \
        "COV-2 (<sce:always>): holds within: the most events from outside (4) reached" \
        "the machine altered in 10 ways" \
        "no guarantee notices: transition 0 of state \`locked\` taken out"
    # docs/adr/0115, D16: an invariant is held to the alterations of the
    # machine as a guarantee is. Each of the locker's invariants and its
    # guarantee is broken by an alteration, so the judgement holds; an
    # invariant no alteration breaks fails it, refused by name.
    judge_properties published_values_invariant_properties.scxml published_values_exploration.scxml 0 \
        "every property holds as judged"
    judge_properties published_values_invariant_coverage_properties.scxml published_values_exploration.scxml 1 \
        "takes_counted (<sce:invariant>): holds within: the most events from outside (3) reached" \
        "takes_unsigned (<sce:invariant>): holds within: the most events from outside (3) reached"
    PROPERTIES_FLAGS=()
fi

# The tests of the judges the Rust lanes cannot run, since they need the pinned
# Java runtime, TLC and Apalache installed above, run here by their names
# (scripts/lib/ignored_tests.sh), beside the fixtures: a violating run that
# names one property of several, the Houdini fixture's fixed point and its
# record, each printed form of `tla_print` read by TLC as the formula it
# means, the one graph of the turnstile's states, which decides each check
# as a run of TLC that makes it alone does, each verdict of a judgement of
# the turnstile, which is TLC's of its check alone with the same account and
# scenario of a violation, each judgement of a machine of the properties
# fixture that makes a send with a delay, the same under the fairness to the
# first send pending of each kind as under the fairness to each send by its
# mark (docs/adr/0115, the amendment of 2026-12-14), four pairs of its
# properties document and exploration kept as the oracle of that writer, the
# deployment verdicts' run without discarding stale frames, whose lines
# come back as the documents',
# the labelled graph the judge's writer writes into the pipe the judge
# reads, which is the graph TLC writes whole of the module, state for
# state, and decides each check of it as its run does, the graph labelled by the
# step, which is the graph of the module it labels, a model of the manifest
# keeping its states and its verdicts under its labels, the pinned TLC
# read by the codes of its messages (docs/adr/0217, D5), a fold of a
# sequence as long as a protocol's bulk message by the judge's folds, and
# the imports fixture's client refining the service it imports, its digest
# written by --record (docs/adr/0220), a unit of the consumer fixture named
# with --unit judged alone (docs/adr/0226), a judgement of properties asked
# again with --stored, which reads each run whose key did not move, of the
# turnstile and of the members of a deployment (docs/adr/0230), and the
# obligations of the lamp's first candidate discharged
# under Apalache, their judgments written, judged and recomputed
# (docs/adr/0169, D6 and D9). The fixture of event runs is formal-traces' (its test is run there).
if [[ "$MODE" == whole || "$MODE" == fixtures ]]; then
    source "$(dirname "${BASH_SOURCE[0]}")/../lib/ignored_tests.sh"
    sce_gate_ignored_tests -p sce-build --features cli --test formal_judge -- \
        a_violation_among_several_properties_is_of_the_one_the_run_names \
        the_houdini_fixture_records_its_fixed_point_and_needs_its_candidate \
        every_printed_form_is_the_formula_it_means \
        the_imports_fixture_refines_the_service_it_imports \
        a_unit_named_is_the_only_unit_judged \
        a_judgement_asked_again_reads_each_run_whose_key_did_not_move \
        a_deployment_judges_again_the_member_that_moved_alone
    sce_gate_ignored_tests -p sce-gen-formal --features cli --lib -- \
        formal::verdicts::tests::the_graph_of_the_states_decides_each_check_as_tlc_does \
        formal::verdicts::tests::each_verdict_of_a_judgement_is_tlcs_of_its_check_alone \
        formal::verdicts::tests::owed_by_kind_as_by_mark_pulse \
        formal::verdicts::tests::owed_by_kind_as_by_mark_watch_unarmed \
        formal::verdicts::tests::owed_by_kind_as_by_mark_turnstile_unpaid_refines \
        formal::verdicts::tests::owed_by_kind_as_by_mark_timer_errors \
        formal::verdicts::deployment::tests::the_run_without_discarding_stale_frames_comes_back_as_document_lines \
        formal::tlc::tests::the_labelled_graph_is_the_graph_tlc_writes_whole \
        formal::tlc::tests::the_graph_labelled_by_the_step_is_the_graph_of_the_module \
        formal::tlc::tests::a_model_of_the_manifest_keeps_its_states_and_its_verdicts_under_its_labels \
        formal::tlc::tests::the_pinned_tlc_is_read_by_the_codes_of_its_messages \
        formal::tlc::tests::a_fold_of_a_protocols_length_is_judged_by_tlc
    sce_gate_ignored_tests -p sce-build --features cli \
        --test a_judgment_and_a_grandfather_list_are_written_by_the_generator -- \
        the_lamps_obligations_are_discharged_and_judged_by_their_records \
        a_recomputation_voids_the_record_whose_verdict_it_does_not_reach
fi
