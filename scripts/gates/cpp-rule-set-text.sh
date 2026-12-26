#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: cpp-rule-set-text.yml
#
# No tracked header the C++ rule set holds gains a `#pragma`, loses its include
# guard or includes a file after code (docs/adr/0236, D1, and D6 with its
# amendment of 2026-12-26).
#
# These are the classes of the rule set a text shows and no compiler is needed
# for, so they are judged before a landing. What is still owed of them stands in
# tools/cpp-rule-set/baseline.tsv, held both ways: a finding it does not count
# fails, and so does a count no finding stands behind.
#
# A baseline that a commit clears is written by the tool and by nobody's hand:
#   python3 tools/cpp-rule-set/text_classes.py --write-baseline

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

sce_gate_step "the reader's own cases"
python3 tools/cpp-rule-set/test_text_classes.py \
    || sce_gate_fail "the reader of the text classes failed its own cases, so its verdict cannot be read"

sce_gate_step "the text classes of every tracked header the rule set holds"
python3 tools/cpp-rule-set/text_classes.py \
    || sce_gate_fail "a header holds a text class other than tools/cpp-rule-set/baseline.tsv says; each is named above"
