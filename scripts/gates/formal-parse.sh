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
# them where a module extends one. No run is made.
#
# The judge is `sce-codegen formal models --units parse` (docs/adr/0146). A
# module SANY refuses is one every run that reads it answers 150 for, so
# formal-models fails whole on it; that gate is audited after landing
# (`ci_only`), and twice a Values.tla TLC could not parse reached main and was
# found only there, on 2026-12-04 and 2026-12-08. Reading every module takes
# seconds, so a push judges this one.
#
# Runs in the host image, as formal-models does. The pinned Java runtime, TLC
# and Apalache are fetched by `sce-codegen formal install` below and admitted by
# their digests, or found in the image's home; the judge itself never fetches.
# Without one of them the judge exits 15 (`formal/tool-unavailable`), which is
# "could not run" and no verdict about the modules.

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
    local status=0
    target/debug/sce-codegen formal models --units parse --workers "$WORKERS" --manifest "$1" \
        || status=$?
    case "$status" in
        0) ;;
        15) sce_gate_cannot_run "not the pinned Java runtime, TLC or Apalache: sce-codegen formal install" ;;
        *) sce_gate_fail "a module beside $1 is refused by SANY, or the manifest is not as the modules are" ;;
    esac
}

parse docs/formal/models.json
parse sce-build/tests/fixtures/formal_consumer/formal/models.json
parse sce-build/tests/fixtures/formal_theorems/formal/models.json
parse sce-build/tests/fixtures/formal_houdini/formal/models.json
