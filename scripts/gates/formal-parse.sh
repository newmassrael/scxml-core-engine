#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: formal-models.yml
#
# Every module of docs/formal, and of each fixture manifest the gate
# formal-models judges, read by SANY, the parser TLC reads a model with, as a
# run of that gate reads it: the modules beside the manifest and the semantics
# the judge carries, staged together, each read alone with the pinned Java
# runtime and the pinned TLC, and the pinned Apalache's standard modules beside
# them where a module extends one. A lemma module of a theorem is not read
# here: no run of TLC reads it, it extends the library of the TLAPS that proves
# it, which TLC's SANY does not hold, and formal-theorems reads it with that
# library (docs/adr/0179, D2). Then the modules the properties judge writes of
# each pair of documents of sce-build/tests/fixtures/formal_properties that
# formal-models runs it on, read the same way. And each module a run of
# Apalache checks (a symbolic run's, an inductive invariant's model, a Houdini
# entry's) typed by the pinned Apalache's type checker alone, as every run of
# Apalache types it first. No run is made.
#
# The judges are `sce-codegen formal models --units parse` (docs/adr/0146) and
# `sce-codegen formal properties --parse` (docs/adr/0115, D15). A module SANY
# refuses is one every run that reads it answers 150 for, so formal-models
# fails whole on it; that gate is audited after landing
# (`ci_only`), and twice a Values.tla TLC could not parse reached main and was
# found only there, on 2026-12-04 and 2026-12-08. A module the type checker
# refuses is one every run of Apalache answers 120 for: Values.tla's strict
# folds, whose steps it could not type, ended every symbolic run of
# formal-symbolic so from 2026-12-11, a lane audited after landing too
# (docs/adr/0115, D15, "Labelled by the alias"). Reading and typing the
# modules makes no run, which is seconds for each manifest and each pair of
# documents where the runs are minutes. The builds around it are not seconds
# where the landing queue judges, so this gate is audited after landing too
# (docs/adr/0196).
#
# Runs in the host image, as formal-models does. The pinned Java runtime, TLC
# and Apalache are fetched by `sce-codegen formal install` below and admitted by
# their digests, or found in the image's home; the judge itself never fetches.
# Without one of them, or where one runs out of the memory the judge gives it,
# the judge judged nothing and the gate could not run (`sce_gate_judge_ran` in
# lib.sh), which is no verdict about the modules.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# `target/debug/sce-codegen` is built by `codegen-build`, which the registry
# names as this gate's dependency.
for tool in java tlc apalache; do
    install=0
    target/debug/sce-codegen formal install --tool "$tool" || install=$?
    case "$install" in
        0) ;;
        15) sce_gate_cannot_run "the pinned $tool could not be fetched or admitted" ;;
        *) sce_gate_fail "sce-codegen formal install --tool $tool ended $install" ;;
    esac
done

# The processors this unit was given (`sce_build_jobs`), one module read by
# each at a time.
WORKERS="$(sce_build_jobs)"

parse() {
    sce_gate_part "$1" modules_are_read "$1"
}
modules_are_read() {
    local status=0
    target/debug/sce-codegen formal models --units parse --workers "$WORKERS" --manifest "$1" \
        || status=$?
    sce_gate_judge_ran "$status" "not the pinned Java runtime, TLC or Apalache: sce-codegen formal install"
    (( status == 0 )) || sce_gate_fail "a module beside $1 is refused by SANY, or the manifest is not as the modules are"
}

parse docs/formal/models.json
parse sce-build/tests/fixtures/formal_consumer/formal/models.json
parse sce-build/tests/fixtures/formal_theorems/formal/models.json
parse sce-build/tests/fixtures/formal_houdini/formal/models.json
# The imports fixture (docs/adr/0220): the service, and the consumer whose
# client is read with the service it imports staged beside it.
parse sce-build/tests/fixtures/formal_imports/service/formal/models.json
parse sce-build/tests/fixtures/formal_imports/consumer/formal/models.json

# Each pair of documents formal-models runs the properties judge on
# (docs/adr/0115, D15), read as that judge reads it and no run made: the
# modules it writes of the properties and the exploration, staged as each of
# its runs stages them, each root a run names read by SANY alone and judged
# from SANY's report, since SANY ends 0 after a semantic error as well
# (`sce-codegen formal properties --parse`). `$1` the properties, `$2` the
# exploration, `$3` the status the reading must end with, and each further
# argument a flag for it. A document the judge refuses before any run is
# refused here alike, so the one formal-models holds to its refusal ends 1.
PROPERTIES=sce-build/tests/fixtures/formal_properties
declare -A READ_PAIRS=()
parse_properties() {
    READ_PAIRS["$1 $2"]=1
    sce_gate_part "$1 $2${5:+ with $5}" properties_are_read "$@"
}
properties_are_read() {
    local properties="$PROPERTIES/$1" exploration="$PROPERTIES/$2" expected="$3"
    local status=0
    shift 3
    target/debug/sce-codegen formal properties --parse --workers "$WORKERS" \
        --properties "$properties" --exploration "$exploration" "$@" || status=$?
    sce_gate_judge_ran "$status" "not the pinned Java runtime, TLC or Apalache: sce-codegen formal install"
    (( status == expected )) \
        || sce_gate_fail "$properties with $exploration ended $status, and must end $expected: SANY refuses a module the judge writes of them, or the judge a document"
}

parse_properties turnstile_properties.scxml turnstile_exploration.scxml 0
parse_properties turnstile_broken_properties.scxml turnstile_exploration.scxml 0
parse_properties turnstile_unreachable_properties.scxml turnstile_quiet_exploration.scxml 0
parse_properties turnstile_vacuous_properties.scxml turnstile_exploration.scxml 0
parse_properties turnstile_assumes_itself_properties.scxml turnstile_exploration.scxml 1
parse_properties turnstile_refines_properties.scxml turnstile_exploration.scxml 0
parse_properties turnstile_unpaid_refines_properties.scxml turnstile_unpaid_exploration.scxml 0
parse_properties turnstile_still_refines_properties.scxml turnstile_exploration.scxml 0
parse_properties bounded_wait_properties.scxml bounded_wait_exploration.scxml 0
parse_properties bounded_wait_properties.scxml bounded_wait_open_exploration.scxml 0
parse_properties settled_wait_counted_properties.scxml settled_wait_counted_exploration.scxml 0
parse_properties settled_wait_properties.scxml settled_wait_exploration.scxml 0
parse_properties supply_properties.scxml supply_exploration.scxml 0
parse_properties common_cause_properties.scxml common_cause_exploration.scxml 0
parse_properties supply_rearmed_properties.scxml supply_rearmed_exploration.scxml 0
parse_properties echo_properties.scxml echo_exploration.scxml 0
parse_properties volley_properties.scxml volley_exploration.scxml 0
parse_properties volley_properties.scxml volley_exploration.scxml 0 --deploy "$PROPERTIES/volley_tight_deploy.yaml"
parse_properties volley_properties.scxml volley_exploration.scxml 0 --deploy "$PROPERTIES/volley_deploy.yaml"
parse_properties door_properties.scxml door_exploration.scxml 0
parse_properties door_properties.scxml door_alarm_exploration.scxml 0
parse_properties static_counter_properties.scxml static_counter_exploration.scxml 0
parse_properties static_shapes_properties.scxml static_shapes_exploration.scxml 0
parse_properties lift_level_properties.scxml lift_level_exploration.scxml 0
parse_properties lift_release_properties.scxml lift_release_exploration.scxml 0
parse_properties pulse_properties.scxml pulse_exploration.scxml 0
parse_properties timer_errors_properties.scxml timer_errors_exploration.scxml 0
parse_properties internal_timer_properties.scxml internal_timer_exploration.scxml 0
parse_properties internal_timer_external_properties.scxml internal_timer_external_exploration.scxml 0
parse_properties deployed_delay_properties.scxml deployed_delay_exploration.scxml 0
parse_properties beacon_properties.scxml beacon_exploration.scxml 0
parse_properties deployed_reads_properties.scxml deployed_reads_exploration.scxml 0
parse_properties logged_joins_properties.scxml logged_joins_exploration.scxml 0
parse_properties cantp_properties.scxml cantp_exploration.scxml 0
parse_properties cantp_properties.scxml cantp_relay_exploration.scxml 0
parse_properties blob_holder_properties.scxml blob_holder_exploration.scxml 0
parse_properties sends_properties.scxml sends_exploration.scxml 0
parse_properties sends_properties.scxml sends_silent_exploration.scxml 0
parse_properties sends_alone_properties.scxml sends_alone_exploration.scxml 0
parse_properties console_properties.scxml console_exploration.scxml 0
parse_properties console_properties.scxml console_silent_exploration.scxml 0
parse_properties watch_properties.scxml watch_exploration.scxml 0
parse_properties watch_properties.scxml watch_unarmed_exploration.scxml 0
parse_properties watch_properties.scxml watch_stale_exploration.scxml 0
parse_properties holders_properties.scxml holders_exploration.scxml 0
parse_properties holders_properties.scxml holders_double_exploration.scxml 0
parse_properties guard_properties.scxml guard_exploration.scxml 0
parse_properties guard_properties.scxml guard_hasty_exploration.scxml 0
parse_properties guard_properties.scxml guard_composed_exploration.scxml 0
parse_properties guard_properties.scxml guard_composed_hasty_exploration.scxml 0
parse_properties guard_properties.scxml guard_composed_pair_exploration.scxml 0
parse_properties guard_durable_revocation_properties.scxml guard_durable_revocation_exploration.scxml 0
parse_properties guard_revocation_properties.scxml guard_revocation_exploration.scxml 0
parse_properties shelf_order_properties.scxml shelf_exploration.scxml 0
parse_properties shelf_order_properties.scxml shelf_phantom_exploration.scxml 0
parse_properties shelf_properties.scxml shelf_exploration.scxml 0
parse_properties shelf_properties.scxml shelf_rash_exploration.scxml 0
parse_properties shelf_properties.scxml shelf_composed_exploration.scxml 0
parse_properties shelf_properties.scxml shelf_composed_rash_exploration.scxml 0
parse_properties turnstile_coverage_properties.scxml turnstile_exploration.scxml 0
parse_properties published_values_refines_properties.scxml published_values_exploration.scxml 0
parse_properties aliased_kinds_properties.scxml aliased_kinds_exploration.scxml 0
parse_properties decimal_target_properties.scxml decimal_target_exploration.scxml 0
parse_properties decimal_target_truncated_properties.scxml decimal_target_truncated_exploration.scxml 0
parse_properties held_values_properties.scxml held_values_exploration.scxml 0
parse_properties published_values_text_properties.scxml published_values_exploration.scxml 0
parse_properties published_values_enum_properties.scxml published_values_exploration.scxml 0
parse_properties published_values_record_properties.scxml published_values_exploration.scxml 0
parse_properties published_values_optional_properties.scxml published_values_exploration.scxml 0
parse_properties published_values_invariant_properties.scxml published_values_exploration.scxml 0
parse_properties open_shape_properties.scxml open_shape_exploration.scxml 0
parse_properties open_shape_partial_properties.scxml open_shape_partial_exploration.scxml 0
parse_properties view_pages_properties.scxml view_pages_exploration.scxml 0
parse_properties label_desk_properties.scxml label_desk_exploration.scxml 0
parse_properties price_desk_properties.scxml price_desk_exploration.scxml 0
parse_properties teller_desk_properties.scxml teller_desk_exploration.scxml 0
parse_properties hall_properties.scxml hall_exploration.scxml 0
parse_properties placard_properties.scxml placard_exploration.scxml 0
parse_properties placard_peer_properties.scxml placard_peer_exploration.scxml 0
parse_properties placard_peer_broken_properties.scxml placard_peer_exploration.scxml 0
parse_properties tray_properties.scxml tray_exploration.scxml 0
parse_properties kind_desk_properties.scxml kind_desk_exploration.scxml 0
parse_properties listen_properties.scxml listen_exploration.scxml 0
parse_properties listen_lost_properties.scxml listen_lost_exploration.scxml 0
parse_properties listen_ended_properties.scxml listen_exploration.scxml 0
parse_properties published_values_deployed_properties.scxml published_values_deployed_exploration.scxml 0
parse_properties open_shape_deployed_properties.scxml open_shape_deployed_exploration.scxml 0
parse_properties common_cause_deployed_properties.scxml common_cause_deployed_exploration.scxml 0
parse_properties guard_rung_durable_properties.scxml guard_rung_composed_exploration.scxml 0
parse_properties guard_rung_properties.scxml guard_settled_composed_exploration.scxml 0
parse_properties order_properties.scxml order_composed_exploration.scxml 0
parse_properties order_loose_properties.scxml order_loose_composed_exploration.scxml 0
parse_properties order_properties.scxml order_exploration.scxml 0
parse_properties order_loose_properties.scxml order_loose_exploration.scxml 0
parse_properties lend_properties.scxml lend_exploration.scxml 0
parse_properties lend_properties.scxml lend_hasty_exploration.scxml 0
parse_properties lend_properties.scxml lend_composed_exploration.scxml 0
parse_properties lend_properties.scxml lend_composed_hasty_exploration.scxml 0
parse_properties talk_properties.scxml talk_exploration.scxml 0
parse_properties talk_properties.scxml talk_eager_exploration.scxml 0
parse_properties talk_properties.scxml talk_composed_exploration.scxml 0
parse_properties talk_properties.scxml talk_composed_eager_exploration.scxml 0
parse_properties published_values_invariant_coverage_properties.scxml published_values_exploration.scxml 0
parse_properties keeper_refines_properties.scxml keeper_exploration.scxml 0

# Every pair formal-models runs the properties judge on is read above: a pair
# added there alone would be judged only after landing, as the modules were
# before this gate. The pairs are counted, since a pattern that matches no line
# of formal-models.sh, its call renamed or the file moved, would hold every one
# of no pairs and pass.
part_judged_pairs() {
    local judged pairs=0
    while read -r judged; do
        pairs=$((pairs + 1))
        [[ -n "${READ_PAIRS[$judged]:-}" ]] \
            || sce_gate_fail "formal-models judges $judged, which this gate does not read: add it to scripts/gates/formal-parse.sh"
    done < <(sed -nE 's/^[[:space:]]*(judge_properties|properties_are_judged) ([^[:space:]]+) ([^[:space:]]+) .*/\2 \3/p' \
        scripts/gates/formal-models.sh)
    (( pairs > 0 )) \
        || sce_gate_fail "no line of scripts/gates/formal-models.sh is a judge_properties or properties_are_judged call this gate reads, so no pair formal-models judges was held to being read here"
}
sce_gate_parts judged_pairs

# Tests the Rust lanes cannot run, since they need the pinned tools, run here,
# where they were installed above, by their names (scripts/lib/ignored_tests.sh):
# the first imitates a generation that defines `Refines` twice, which the
# reading above must refuse though SANY ends 0 on it; the second holds the
# pinned Apalache's type checker to typing Values.tla and to refusing a step
# of a fold it cannot type, which the typing above must read as a refusal.
source "$(dirname "${BASH_SOURCE[0]}")/../lib/ignored_tests.sh"
sce_gate_ignored_tests -p sce-build --features cli --test formal_judge -- \
    a_generation_that_defines_refines_twice_is_refused_by_sany \
    apalache_types_the_values_and_refuses_a_fold_step_it_cannot_type
