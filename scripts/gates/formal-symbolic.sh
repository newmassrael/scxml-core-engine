#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: formal-symbolic.yml
#
# The symbolic runs of docs/formal/models.json under Apalache (docs/adr/0156,
# D17): each holding run a model's `symbolic` names checked again for the
# invariants its configuration names, over every behaviour of at most the depth
# of the run's search less one, the depth the run records in the manifest.
#
# The judge is `sce-codegen formal models --units symbolic` (docs/adr/0146),
# the judge of formal-models taking the symbolic runs alone; formal-models takes
# the rest (`--units runs`), the TLC search of each run a symbolic run names
# among them, which holds the depth recorded here to the one TLC finds. A
# symbolic run is judged apart because its cost is the SMT solver's at its
# bound and follows neither the count of states nor the depth its run records.
# Measured 2026-12-04 on a build machine, one core each: the TLC search of each
# run a symbolic run names took about a second, and Apalache at the bound about
# 95 minutes for W3CTest388Flat (8 steps), about 30 for W3CTest570Flat (8),
# under 10 for W3CTest403cFlat (6) and under one for ExitMomentFlat (2);
# DoorFlat, of a chart that calls a seam (docs/adr/0170), is not measured
# yet. Mixed into formal-models' three parts of 75 minutes, one part held two
# of them and never ended.
#
# Runs in the host image. The pinned Java runtime, TLC and Apalache are fetched
# by `sce-codegen formal install` below and admitted by their digests, or found
# in the image's home: the judge admits TLC before any run, and TLC's standard
# modules `Apalache` and `Variants` are the pinned Apalache's. The judge itself
# never fetches, and never runs the JDK the image carries for the Kotlin lanes.
# Without the pinned runtime, TLC or Apalache, or where Apalache runs out of the
# memory the judge gives it, the judge judged nothing and the gate could not
# run (`sce_gate_judge_ran` in lib.sh), which is no verdict about the models.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# `target/debug/sce-codegen` is built by `codegen-build`, which the registry
# names as this gate's dependency.
# In parts (ADR 0120, D3): when SCE_FORMAL_SYMBOLIC_SHARD names `k/N`, as the
# lane's jobs and a landing's units do, the k-th part of this repository's
# symbolic runs (`shard_runs` in sce-build/crates/formal/src/formal/models.rs, whose unit test
# holds the parts to every symbolic run once and to no other unit). Each weighs
# one, so as many parts as symbolic runs are one run each. Unset, every one.
SHARD_ARGS=()
if [[ -n "${SCE_FORMAL_SYMBOLIC_SHARD:-}" ]]; then
    SHARD_ARGS=(--shard "$SCE_FORMAL_SYMBOLIC_SHARD")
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

# One worker: no run of TLC is searched here, and Apalache is one process whose
# solver keeps one core busy, so a unit is given no more than it uses.
status=0
target/debug/sce-codegen formal models --workers 1 --units symbolic \
    --manifest docs/formal/models.json ${SHARD_ARGS[@]+"${SHARD_ARGS[@]}"} || status=$?
sce_gate_judge_ran "$status" "not the pinned Java runtime, TLC or Apalache: sce-codegen formal install"
(( status == 0 )) || sce_gate_fail "a symbolic run is not as docs/formal/models.json declares it"
