#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: none
#
# The tests of the package `sce-repository-tests` that a landing asks: each
# answers in seconds, links nothing of the generator, and turns red for a change
# whose author had no reason to run it. A symbol is renamed and the ledger binds
# the old name; a file is moved and a decision's row still names where it stood;
# a `match` of a new module lets a new backend fall through.
#
# The registry entry says why these, and which test joins them when the crate
# `text` of docs/adr/0245 is cut.
#
# In a target directory of its own: another gate of a landing links programs into
# `target/` too, and cargo's lock is held for a build and not for the run after it
# ("The gates that run beside others on a machine" in
# tools/git-hooks/gate_registry.py).

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

sce_gate_run_suite "the tests of the repository a landing asks" \
    cargo test --target-dir target/repository-checks -p sce-repository-tests ${SCE_GATE_NO_FAIL_FAST:+--no-fail-fast} \
        --test every_ledger_binding_names_what_its_file_holds \
        --test lowering_decision_ledger \
        --test a_backend_is_decided_at_every_site_and_listed_once
