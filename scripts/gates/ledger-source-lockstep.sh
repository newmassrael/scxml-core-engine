#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: spec-snapshot-drift.yml
#
# Every design ledger (docs/sce-ledger/*, docs/spec/synth) holds the sections of
# the document it is made from, by the same titles and parents.
#
# Mnemosyne's validators read the stores alone, so a chapter written into
# SCE_MESH.md and not entered into its ledger is green to all of them, and a cite
# of it is refused in the change of whoever first writes one.
#
# What the program prints names each difference and the command that carries it.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

python3 tools/mnemosyne-adoption/ledger_source_lockstep.py \
    || sce_gate_fail "a design ledger and the document it is made from disagree: the lines above name each difference and what carries the document into the store"

sce_gate_step "the design ledgers hold the sections of their documents"
