#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: formal-traces.yml
#
# The recorded runs of the code under TLC, as docs/formal/traces.json declares
# them (docs/adr/0115, D4 and D8): every run a lane's trace port wrote accepted
# as a behaviour of the model it names, and every altered run, one field of one
# step given another value, refused at the very step that was altered.
#
# The judge is `sce-codegen formal traces` (docs/adr/0146), the command a
# consumer runs on its own manifest. Its own checks are its unit tests, which
# the Rust lanes run; that a recorded run is the run the code makes now is held
# by the lane that records it (the Rust lane's
# `a_run_is_a_behaviour_of_its_model`).
#
# The first part also judges the fixture of event runs
# (sce-build/tests/fixtures/formal_events, docs/adr/0211, D9 to D12), shaped
# as a consumer's: a model a person wrote in one directory, and below it the
# manifest, the map modules and the runs of code that is no document's, each
# a behaviour of the model through its map or refused where it is declared to
# be. TLC alone judges them, a second or two a run, and no lane of this
# repository records an event run, so nothing else runs that judge on TLC.
#
# Runs in the host image. The pinned Java runtime and TLC are fetched by
# `sce-codegen formal install` below and admitted by their digests, or found in
# the image's home; so is the pinned Apalache, whose standard modules
# `Apalache` and `Variants` TLC is given for a model beside the traces that
# extends them, and which accepts each run again at the length TLC found it
# (docs/adr/0156, D17). The judge itself never fetches, and never runs the JDK
# the image carries for the Kotlin lanes.
# Without a pinned tool or its runtime, or where a tool runs out of the memory
# the judge gives it, the judge judged nothing and the gate could not run
# (`sce_gate_judge_ran` in lib.sh), which is no verdict about the runs.
#
# Apalache's validation of each run TLC accepts, not TLC, is the gate's time.
# Measured 2026-12-06 on build machines (Apalache 0.63.0), one document's run
# alone: about 400 s for W3CTest388 (700 s beside another run), 530 to 1300 s
# for W3CTest570, 180 to 290 s for W3CTest403c, 93 to 125 s for
# StaticOverflow, 296 to 407 s for StaticWrappingCounter and 150 to 210 s for
# StaticHostCall, where a run of TLC takes a second or two. So the lane judges
# the manifest in parts.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# `target/debug/sce-codegen` is built by `codegen-build`, which the registry
# names as this gate's dependency.
# In parts (ADR 0120, D3): when SCE_FORMAL_TRACES_SHARD names `k/N`, as the
# lane's jobs and a landing's units do, the k-th part of the recorded runs
# (`shard_runs` in sce-build/crates/formal/src/formal/traces.rs, whose unit test holds the
# parts to every unit once). A unit is every run of one model under one of its
# configurations, so the seven lanes' runs of a document, which ask the
# checkers the same runs, are judged in one part and each run of a checker is
# made once there. Every part checks the manifest's declaration whole. Unset,
# every run.
SHARD_ARGS=()
FIRST_PART=1
if [[ -n "${SCE_FORMAL_TRACES_SHARD:-}" ]]; then
    SHARD_ARGS=(--shard "$SCE_FORMAL_TRACES_SHARD")
    [[ "$SCE_FORMAL_TRACES_SHARD" == 1/* ]] || FIRST_PART=0
fi

for tool in java tlc apalache; do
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
# run of TLC given them one after another, never TLC's `auto`
# (sce-build/crates/formal/src/formal/tlc.rs says why).
#
# The memory, 14000 megabytes and not `auto`: each virtual machine the judge
# runs, one at a time, may use that much, of which Apalache's heap is 8400
# (`Memory::of_total` in sce-build/crates/formal/src/formal/tlc.rs: a tenth kept back, two
# thirds of the rest). Measured 2026-12-06, the heap of 3600 megabytes a total
# of 6000 gives ran out validating W3CTest388 and StaticHostCall, and the heap
# of 8400 a total of 14000 gives validated both. `auto` is what the process may use when the judge
# starts, which on a hosted runner of 16 GB, after the generator's build, can
# leave Apalache a heap under 8 GB; 14000 leaves the runner's system and Docker
# the rest. The registry's `peak_gb` asks a build machine for as much.
status=0
target/debug/sce-codegen formal traces --workers "$(sce_build_jobs)" \
    --memory 14000 --manifest docs/formal/traces.json \
    ${SHARD_ARGS[@]+"${SHARD_ARGS[@]}"} || status=$?
sce_gate_judge_ran "$status" "not the pinned Java runtime, TLC or Apalache: sce-codegen formal install"
(( status == 0 )) || sce_gate_fail "a recorded run is not as docs/formal/traces.json declares it"

# The fixture of event runs, whole, by the first part alone: five runs and
# their altered runs, which TLC judges in seconds. Then, by the same part, the
# event runs of this repository's own code (docs/formal/runs/traces.json): the
# run of the server's subscriptions against docs/formal/Subscriptions.tla
# (docs/adr/0152, D10), which the Rust lane's
# `the_run_of_the_subscriptions_is_the_one_the_model_judges` holds to the code.
if [[ "$FIRST_PART" == 1 ]]; then
    for EVENTS_MANIFEST in sce-build/tests/fixtures/formal_events/formal/trace/traces.json \
        docs/formal/runs/traces.json; do
        status=0
        target/debug/sce-codegen formal traces --workers "$(sce_build_jobs)" \
            --memory 14000 --manifest "$EVENTS_MANIFEST" || status=$?
        sce_gate_judge_ran "$status" "not the pinned Java runtime, TLC or Apalache: sce-codegen formal install"
        (( status == 0 )) || sce_gate_fail "an event run is not as $EVENTS_MANIFEST declares it"
    done
fi

# The test of the judge of event runs the Rust lanes cannot run, since it needs
# the pinned tools installed above, run here by its name
# (scripts/lib/ignored_tests.sh), by the first part alone: the fixture judged
# from a directory outside this repository, a map that cheats changing no
# verdict, and the model without its quota and a refusal declared one event
# early each refused.
if [[ "$FIRST_PART" == 1 ]]; then
    source "$(dirname "${BASH_SOURCE[0]}")/../lib/ignored_tests.sh"
    sce_gate_ignored_tests -p sce-build --features cli --test formal_judge -- \
        the_events_fixture_is_judged_as_declared_and_within_its_model
fi
