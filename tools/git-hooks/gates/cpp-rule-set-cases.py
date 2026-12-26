# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `cpp-rule-set-cases`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# docs/adr/0236, D6 and its amendment of 2026-12-26: each construct query of the
# C++ rule set finds what its cases mark and nothing else. It is the gate that
# names the rule set's image, so the push that lands it publishes the image the
# gate of the rule set runs in.
{
    "workflows": ["cpp-rule-set-cases.yml"],
    "runner_workflow": True,
    # The queries, their cases and the tool that reads them. The workflow's
    # `paths:` lists the same, which `ci-only-coverage` holds.
    "extra": ["tools/cpp-rule-set/**"],
    # clang-query of the release the corpus is compiled with, in the image of
    # the rule set: a query reads a clang's syntax tree, and another release may
    # answer another way.
    "container": "tools/ci-images/cpp-rule-set/Containerfile",
    "needs": ["docker"],
    "ci_only": "its image is published by the push that lands it, and a landing "
               "that asked for it before would build the image where it runs. "
               "cpp-rule-set-cases.yml runs it on every change to a query, a "
               "case, the tool or the image. The landing that brings the gate of "
               "the rule set makes it a landing's (docs/adr/0236, amendment of "
               "2026-12-26).",
    # ESTIMATED: the 23 queries took 17 s one after another on a workstation
    # with clang-query 19.1.7, each a process of its own that parses a few
    # headers, and the unit tests under a second. The image was not timed.
    "cost_s": 20,
    "summary": "each construct query of the C++ rule set finds what its cases mark",
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
}
