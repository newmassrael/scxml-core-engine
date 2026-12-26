#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: forge-conformance.yml
#
# Python arm of the forge conformance suite (forge-conformance.yml).
#
# No build step, so this is the cheapest of the four language arms.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# The generated cases in numerical_reference.json are the model's output
# (tests/forge/conformance/gen_cases.py, E11): a file the generator would not
# write is either hand-edited in a generated line or stale against the model,
# and every arm below would then be held to cases nobody can reproduce. Run
# here because this arm has no build step and Python is all it needs.
part_cases() {
    sce_gate_tested -- python3 tests/forge/conformance/gen_cases.py --check \
        || sce_gate_fail "generated conformance cases are stale — run tests/forge/conformance/gen_cases.py"
}

part_conformance() {
    sce_gate_tested --cwd backends/python/forge-runtime -- env PYTHONPATH=tests python3 -m unittest \
        tests.test_numerical_conformance tests.test_default_round_trip \
        || sce_gate_fail "Python forge conformance"
}
part_ranged() {
    sce_gate_tested --cwd backends/python/forge-runtime -- env PYTHONPATH=tests python3 -m unittest tests.test_ranged \
        || sce_gate_fail "Python forge ranged input integer"
}

# The queue kind's Python arm (SCE Protocol-Synthesis RFC §synth-5-P): the
# contract scenarios and the runtime's properties, the modules the generator
# writes for a queue, and the stress runs, which write their histories into
# the directory SCE_QUEUE_HISTORY_DIR names. The directory is under `target/`
# and emptied first: a file left from an earlier run would be judged in place
# of one this run did not write.
source "$SCE_REPO_ROOT/scripts/lib/sce_codegen.sh"
QUEUE_HISTORIES="$SCE_REPO_ROOT/target/queue-histories/python"
part_queue() {
    rm -rf "$QUEUE_HISTORIES"
    mkdir -p "$QUEUE_HISTORIES"
    sce_gate_tested --cwd backends/python/forge-runtime -- env SCE_QUEUE_HISTORY_DIR="$QUEUE_HISTORIES" \
        PYTHONPATH=tests python3 -m unittest \
        tests.test_queue_runtime tests.test_queue_generated tests.test_queue_history \
        || sce_gate_fail "Python forge queue"
    # 4 capacities recorded 3 times with one producer and one consumer, 6 shapes
    # recorded 25 times and 5 segmented shapes recorded 25 times. A run that
    # recorded fewer would pass the judgement below, so the count is held.
    # Linearizability is judged by the command every backend's histories are
    # judged by, not by a checker of the arm's own.
    shopt -s nullglob
    queue_histories=("$QUEUE_HISTORIES"/*.json)
    shopt -u nullglob
    (( ${#queue_histories[@]} >= 287 )) \
        || sce_gate_fail "Python queue histories: ${#queue_histories[@]} written, expected at least 287"
    "$(sce_codegen_require "$SCE_REPO_ROOT")" check-queue-history "${queue_histories[@]}" \
        || sce_gate_fail "Python queue histories are not linearizable"
}

# The broadcast-log kind's Python arm (RFC §synth-5-S, ADR 0062): the runtime's properties, the
# modules the generator writes for a log, and the stress runs, which write their
# histories into the directory SCE_BROADCAST_HISTORY_DIR names, emptied first for
# the reason above. One log under one lock, so the histories are judged against
# the sequential log of the retention each run was built with.
BROADCAST_HISTORIES="$SCE_REPO_ROOT/target/broadcast-histories/python"
part_broadcast() {
    rm -rf "$BROADCAST_HISTORIES"
    mkdir -p "$BROADCAST_HISTORIES"
    sce_gate_tested --cwd backends/python/forge-runtime -- env SCE_BROADCAST_HISTORY_DIR="$BROADCAST_HISTORIES" \
        PYTHONPATH=tests python3 -m unittest \
        tests.test_broadcast_log_runtime tests.test_broadcast_log_generated \
        tests.test_broadcast_log_history \
        || sce_gate_fail "Python forge broadcast log"
    # 5 shapes recorded 10 times. A run that recorded fewer would pass the
    # judgement below, so the count is held. Linearizability is judged by the
    # command every backend's histories are judged by, not by a checker of the
    # arm's own.
    shopt -s nullglob
    broadcast_histories=("$BROADCAST_HISTORIES"/*.json)
    shopt -u nullglob
    (( ${#broadcast_histories[@]} >= 50 )) \
        || sce_gate_fail "Python broadcast histories: ${#broadcast_histories[@]} written, expected at least 50"
    "$(sce_codegen_require "$SCE_REPO_ROOT")" check-broadcast-history "${broadcast_histories[@]}" \
        || sce_gate_fail "Python broadcast histories are not linearizable"
}

sce_gate_parts cases conformance ranged queue broadcast
