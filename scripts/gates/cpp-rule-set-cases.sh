#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: cpp-rule-set-cases.yml
#
# Each construct query of the C++ rule set finds what its cases mark, and
# nothing else (docs/adr/0236, D6 and its amendment of 2026-12-26).
#
# A query is what the gate of the rule set reads a construct with where no
# compiler flag and no clang-tidy check names it. A matcher that never matches
# would leave its class held by nothing and the gate green, so each is held to
# a file of a few lines that says, line by line, what it finds
# (tools/cpp-rule-set/queries/<class>/). It needs no corpus and no generator,
# and so it is a gate of its own: it answers for a change of a query in the time
# the queries take.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

command -v clang-query-19 >/dev/null 2>&1 \
    || sce_gate_cannot_run "clang-query-19 is not on PATH; the image of the rule set carries it (tools/ci-images/cpp-rule-set/Containerfile)"

sce_gate_step "the tool's own cases"
python3 -m unittest discover -s tools/cpp-rule-set/tests -q \
    || sce_gate_fail "the rule set's tool failed its own cases, so its verdict cannot be read"

sce_gate_step "each query against its cases"
python3 tools/cpp-rule-set/cpp_rule_set.py cases \
    || sce_gate_fail "a construct query does not find what its cases mark, or finds more; each is named above"
