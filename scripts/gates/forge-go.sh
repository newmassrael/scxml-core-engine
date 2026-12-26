#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: forge-conformance.yml
#
# Go arm of the forge conformance suite (forge-conformance.yml).
#
# generate.sh already runs `go build ./conformance/...` as a smoke check, so
# a codegen drift that produces uncompilable Go (the package-alias bug this
# gate was born to catch) surfaces right here.
#
# The regenerate is the expensive half; running the suite it just produced
# costs milliseconds. Building an artifact and then not looking at the
# result is how forge-conformance.yml came to be mirrored in name only.
#
# ./round_trip/generated/ is the tree go-round-trip, which is not committed
# (docs/adr/0097, the amendment of 2026-12-17): round_trip/generate.sh writes
# it before the round-trip tests run, as conformance/generate.sh writes the
# harness, so the tests import what this checkout's generator writes.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

source "$SCE_REPO_ROOT/scripts/lib/sce_codegen.sh"

# The packages this checkout's generator writes, and the two suites over them.
part_generated() {
    ( cd backends/go/forge-runtime/conformance && bash generate.sh ) \
        || sce_gate_fail "Go forge conformance generate"
    sce_gate_parts conformance queue_generated
}
part_conformance() {
    sce_gate_tested --cwd backends/go/forge-runtime -- go test ./conformance/ -count=1 \
        || sce_gate_fail "Go forge conformance"
}
# The packages the generator writes for a queue, under the race detector too.
part_queue_generated() {
    sce_gate_tested --cwd backends/go/forge-runtime -- go test -race -count=1 -run 'Lamport|Scq|Lscq' ./conformance/ \
        || sce_gate_fail "Go forge queue generated packages under the race detector"
}

part_round_trip() {
    ( cd backends/go/forge-runtime/round_trip && bash generate.sh ) \
        || sce_gate_fail "Go forge round-trip generate"
    sce_gate_tested --cwd backends/go/forge-runtime -- go test ./round_trip/ -count=1 \
        || sce_gate_fail "Go forge round-trip"
}

# The runtime's own integer rows: the checked operations of SCE_FORGE.md
# §3.4.1 and the wrapping and saturating ones of §3.4.2 (docs/adr/0063). The
# conformance suite reaches them only through what the generator emits, and no
# other step ran this package's tests.
part_algorithm() {
    sce_gate_tested --cwd backends/go/forge-runtime -- go test ./algorithm/ -count=1 \
        || sce_gate_fail "Go forge runtime integer operations"
}
part_ranged() {
    sce_gate_tested --cwd backends/go/forge-runtime -- go test ./ranged/ -count=1 \
        || sce_gate_fail "Go forge ranged input integer"
}

# The queue kind's Go arm (SCE Protocol-Synthesis RFC §synth-5-P). Go has no
# tool for the memory-model layer, so its evidence is the race detector over
# the runtime's tests (layer 5) and the histories its stress runs write
# (layer 2), which are judged below by the command every backend's histories
# are judged by, not by a checker of the arm's own.
#
# The histories go under `target/`, emptied first: a file left from an earlier
# run would be judged in place of one this run did not write.
QUEUE_HISTORIES="$SCE_REPO_ROOT/target/queue-histories/go"
part_queue() {
    rm -rf "$QUEUE_HISTORIES"
    mkdir -p "$QUEUE_HISTORIES"
    sce_gate_tested --cwd backends/go/forge-runtime \
        -- env SCE_QUEUE_HISTORY_DIR="$QUEUE_HISTORIES" go test -race -count=1 ./queue/ \
        || sce_gate_fail "Go forge queue runtime under the race detector"
    # 4 Lamport capacities recorded 3 times, 6 SCQ shapes recorded 25 times, and
    # 5 segmented shapes (the linked Lamport rings and four of the list of SCQ
    # rings) recorded 25 times. A run that recorded fewer would pass the
    # judgement below, so the count is held.
    shopt -s nullglob
    queue_histories=("$QUEUE_HISTORIES"/*.json)
    shopt -u nullglob
    (( ${#queue_histories[@]} >= 287 )) \
        || sce_gate_fail "Go queue histories: ${#queue_histories[@]} written, expected at least 287"
    "$(sce_codegen_require "$SCE_REPO_ROOT")" check-queue-history "${queue_histories[@]}" \
        || sce_gate_fail "Go queue histories are not linearizable"
}

# The broadcast-log kind's Go arm (RFC §synth-5-S, ADR 0062). The same two kinds of evidence as
# the queue's: the race detector over the runtime's tests, and the histories its
# stress runs write, judged by the command every backend's broadcast histories
# are judged by. The directory is emptied first for the same reason.
BROADCAST_HISTORIES="$SCE_REPO_ROOT/target/broadcast-histories/go"
part_broadcast() {
    rm -rf "$BROADCAST_HISTORIES"
    mkdir -p "$BROADCAST_HISTORIES"
    sce_gate_tested --cwd backends/go/forge-runtime \
        -- env SCE_BROADCAST_HISTORY_DIR="$BROADCAST_HISTORIES" go test -race -count=1 ./broadcastlog/ \
        || sce_gate_fail "Go forge broadcast-log runtime under the race detector"
    # 4 log shapes recorded 25 times. A run that recorded fewer would pass the
    # judgement below, so the count is held.
    shopt -s nullglob
    broadcast_histories=("$BROADCAST_HISTORIES"/*.json)
    shopt -u nullglob
    (( ${#broadcast_histories[@]} >= 100 )) \
        || sce_gate_fail "Go broadcast histories: ${#broadcast_histories[@]} written, expected at least 100"
    "$(sce_codegen_require "$SCE_REPO_ROOT")" check-broadcast-history "${broadcast_histories[@]}" \
        || sce_gate_fail "Go broadcast histories are not linearizable"
}

sce_gate_parts generated round_trip algorithm ranged queue broadcast
