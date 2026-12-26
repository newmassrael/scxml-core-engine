#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: formal-theorems.yml
#
# The theorems of docs/formal/models.json, each proved by TLAPS for every size
# (docs/adr/0179, D4 and D5; docs/adr/0156, D9): its skeleton generated from its
# declaration, nothing taken on trust, every obligation proved and as many as the
# manifest records, and the run with its part taken out left with an obligation
# unproved. The judge is `sce-codegen formal theorems` (docs/adr/0146), the
# command a consumer runs on its own manifest; it passes a manifest that declares
# no theorem, as a consumer that proves none needs. This gate is this
# repository's theorems, and a set of them that is empty is no verdict: the gate
# refuses it, so a manifest that loses its theorems turns it red, not green on
# nothing. A theorem written and never proved whole is owed (docs/adr/0179,
# "Amended 2026-12-14"): the judge reads its skeletons with SANY and proves it
# by no run, and the line it ends on says how many it proved and how many it
# owes; declaring one owed is a change of what a check says, made apart and
# for a reason (formal-isolation). What this gate proves is never empty: the
# fixtures' theorems below are proved by the pinned TLAPS, each test run once.
#
# Before them, the theorems of the fixture of the judge of theorems
# (sce-build/tests/fixtures/formal_theorems, docs/adr/0179; its parts over a
# set, a type invariant by its parts and a declared budget, docs/adr/0221) and
# of the Houdini fixture (sce-build/tests/fixtures/formal_houdini, its theorem
# on the subset Houdini records) proved by the pinned TLAPS, each count of obligations recorded and each part
# needed, and every module of the skeletons the judge prints read by SANY with
# `TLAPS.tla` beside it. Each is a test of sce-build/tests/formal_judge.rs,
# marked `#[ignore]` because it needs TLAPS, which no Rust lane has: this gate
# installs it and runs them by name (scripts/lib/ignored_tests.sh).
#
# Runs in the host image. The pinned Java runtime and TLC are fetched by
# `sce-codegen formal install` below and admitted by their digests, and TLAPS is
# built there from the source its pin names, every input of its build admitted
# by a pin of its own (tools/formal/install/tlaps.sh), into the image's
# home, where a lane keeps it under a key of the pins; a tool already there is
# found and not fetched again. The pinned Apalache brings its standard module
# `Variants`, which the judge gives tlapm where a theorem's model reads it, as
# a model over the semantics does through `Values`; a theorem that reads
# `Apalache` itself is refused before tlapm runs (docs/adr/0179, "Amended
# 2026-12-06: the proof side reads core TLA+"). Where a tool cannot be
# fetched, built or admitted, or tlapm runs out of memory or of time before it
# decides, the gate could not run (`sce_gate_judge_ran` in lib.sh), which says
# nothing about the theorems.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$(dirname "${BASH_SOURCE[0]}")/../lib/ignored_tests.sh"

MANIFEST=docs/formal/models.json

# The theorems the manifest declares, and those of them it owes, counted
# before any tool is fetched.
counted="$(python3 - "$MANIFEST" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as manifest:
    models = json.load(manifest).get("models", [])
theorems = [theorem for model in models for theorem in model.get("theorems", [])]
print(len(theorems), sum(1 for theorem in theorems if "owed" in theorem))
PY
)" || sce_gate_fail "$MANIFEST could not be read as a models manifest"
read -r declared owed <<<"$counted"
[[ "$declared" =~ ^[0-9]+$ && "$owed" =~ ^[0-9]+$ ]] \
    || sce_gate_fail "$MANIFEST could not be counted: $counted"
(( declared > 0 )) \
    || sce_gate_fail "$MANIFEST declares no theorem, and this gate proves this repository's"
sce_gate_step "$MANIFEST declares $declared theorem(s), $owed of them owed"

# `target/debug/sce-codegen` is built by `codegen-build`, which the registry
# names as this gate's dependency.
for tool in java tlc apalache tlaps; do
    install=0
    target/debug/sce-codegen formal install --tool "$tool" || install=$?
    case "$install" in
        0) ;;
        15) sce_gate_cannot_run "the pinned $tool could not be fetched, built or admitted" ;;
        *) sce_gate_fail "sce-codegen formal install --tool $tool ended $install" ;;
    esac
done

sce_gate_ignored_tests -p sce-build --features cli --test formal_judge -- \
    the_theorems_fixture_is_proved_and_needs_its_part \
    every_printed_skeleton_is_parsed_by_sany \
    the_work_z3_spends_is_reported_and_is_the_same_on_every_run \
    the_theorem_by_parts_over_a_set_is_proved_within_its_budget \
    the_houdini_fixtures_theorem_is_proved_and_needs_same \
    an_owed_theorem_is_read_by_sany_and_proved_by_no_run \
    an_owed_theorem_proved_whole_by_name_is_recorded_and_owed_no_more

# The processors this unit was given (`sce_build_jobs`), one tlapm at a time
# for each, never every processor of the machine.
JOBS="$(sce_build_jobs)"

part_theorems() {
    local status=0
    target/debug/sce-codegen formal theorems --jobs "$JOBS" --manifest "$MANIFEST" || status=$?
    sce_gate_judge_ran "$status" "not the pinned TLAPS or Apalache: sce-codegen formal install"
    (( status == 0 )) || sce_gate_fail "a theorem is not proved as $MANIFEST declares it"
}

sce_gate_parts theorems
