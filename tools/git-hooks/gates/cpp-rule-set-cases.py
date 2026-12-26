# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `cpp-rule-set-cases`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# docs/adr/0236, D6 and its amendment of 2026-12-26: each reader of a syntax
# tree the C++ rule set is held by, a construct query or a clang-tidy check,
# finds what its cases mark and nothing else.
{
    "workflows": ["cpp-rule-set-cases.yml"],
    "runner_workflow": True,
    # The queries, the cases and the tool that reads them. The workflow's
    # `paths:` lists the same, which `ci-only-coverage` holds.
    "extra": ["tools/cpp-rule-set/**"],
    # clang-query and clang-tidy of the release the corpus is compiled with, in
    # the image of the rule set: both read a clang's syntax tree, and another
    # release may answer another way.
    "container": "tools/ci-images/cpp-rule-set/Containerfile",
    "needs": ["docker"],
    "ci_only": "it runs in an image of its own, which a build machine that has "
               "not kept it fetches first, for a change few landings make. "
               "cpp-rule-set-cases.yml runs it on every change to a query, a "
               "check, a case, the tool or the image (docs/adr/0236, amendment "
               "of 2026-12-28).",
    # ESTIMATED: the 27 queries took 9 s and the 27 checks 4 s one after another
    # on a workstation, each a process of its own that parses a few headers, and
    # the unit tests under a second. The image was not timed.
    "cost_s": 20,
    "summary": "each query and check of the C++ rule set finds what its cases mark",
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
}
