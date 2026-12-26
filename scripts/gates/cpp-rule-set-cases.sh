#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: cpp-rule-set-cases.yml
#
# Each reader of a syntax tree the C++ rule set is held by finds what its cases
# mark, and nothing else (docs/adr/0236, D6 and its amendment of 2026-12-26).
#
# A construct query is what the gate of the rule set reads a construct with where
# no compiler flag and no clang-tidy check names it, and a check is read by its
# name and, where it says more than one thing, by its message. A matcher that
# never matches and a check whose name no clang-tidy knows find nothing alike,
# and their class would be held by nothing and the gate green. So each is held to
# a file of a few lines that says, line by line, what it finds
# (tools/cpp-rule-set/queries/<class>/ and tools/cpp-rule-set/checks/<check>/). It
# needs no corpus and no generator, and so it is a gate of its own: it answers for
# a change of a query in the time the readers take.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

for tool in clang-query-19 clang-tidy-19; do
    command -v "$tool" >/dev/null 2>&1 \
        || sce_gate_cannot_run "$tool is not on PATH; the image of the rule set carries it (tools/ci-images/cpp-rule-set/Containerfile)"
done

sce_gate_step "the tool's own cases"
python3 -m unittest discover -s tools/cpp-rule-set/tests -q \
    || sce_gate_fail "the rule set's tool failed its own cases, so its verdict cannot be read"

sce_gate_step "each query and each check against its cases"
python3 tools/cpp-rule-set/cpp_rule_set.py cases \
    || sce_gate_fail "a query or a check does not find what its cases mark, or finds more; each is named above"
