#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: formal-theorems.yml
#
# The theorems of the fixture of the judge of theorems
# (sce-build/tests/fixtures/formal_theorems, docs/adr/0179; its parts over a
# set, a type invariant by its parts and a declared budget, docs/adr/0221)
# proved by the pinned TLAPS, each count of obligations recorded and each part
# needed, and every module of the skeletons the judge prints read by SANY with
# `TLAPS.tla` beside it. Each is a test of sce-build/tests/formal_judge.rs,
# marked `#[ignore]` because it needs TLAPS, which no Rust lane has: this gate
# installs it and runs them by name (scripts/lib/ignored_tests.sh).
#
# Runs in the host image. The pinned Java runtime and TLC are fetched by
# `sce-codegen formal install` below and admitted by their digests, and TLAPS is
# built there from the source its pin names, every input of its build admitted
# by a pin of its own (sce-build/src/formal/install_tool.sh), into the image's
# home, where a lane keeps it under a key of the pins; a tool already there is
# found and not fetched again. Where a tool cannot be fetched, built or admitted
# the gate could not run, which says nothing about the theorems.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$(dirname "${BASH_SOURCE[0]}")/../lib/ignored_tests.sh"

# `target/debug/sce-codegen` is built by `codegen-build`, which the registry
# names as this gate's dependency.
for tool in java tlc tlaps; do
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
    the_theorem_by_parts_over_a_set_is_proved_within_its_budget
