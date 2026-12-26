# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `cpp-rule-set`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# docs/adr/0236, D6 and its amendment of 2026-12-26: the machines the C++ lane
# replays, generated with their saved units, and every header of SCE they
# include, compiled alone on GCC 8.3, GCC 9 and clang with libc++, read by
# clang-tidy and clang-query, and replayed on a global `operator new` that
# counts, all held to the findings tools/cpp-rule-set/baseline.tsv still owes.
{
    "workflows": ["cpp-rule-set.yml"],
    "runner_workflow": True,
    # The scenario suite's tree, and the generator of its corpus (see "What a
    # build reads").
    "builds": ["main-tree"],
    "deps": ["codegen-build"],
    # What the gate reads beside what its build reads: the tool with its class
    # table, its queries and its baseline, the reader of the build graph, and the
    # suite that replays the scenarios. The workflow's `paths:` lists every one,
    # which `ci-only-coverage` holds.
    "extra": ["tools/cpp-rule-set/**",
              "tools/interface-standard/interface_standard.py",
              "tests/CMakeLists.txt", "tests/integration/**"],
    # The image of the rule set (docs/adr/0236, D6): the three toolchains and the
    # two readers of clang's release.
    "container": "tools/ci-images/cpp-rule-set/Containerfile",
    "needs": ["docker"],
    "ci_only": "an hour long or more, estimated rather than measured: it builds "
               "the C++ scenario suite in a tree of its own, compiles some four "
               "hundred files on three toolchains and reads them with two "
               "tools. A landing asks for what of the rule set needs no "
               "compiler, cpp-rule-set-text. cpp-rule-set.yml runs it after "
               "landing.",
    # ESTIMATED, no part of it timed: the suite's program first built in 56
    # minutes on a hosted runner, and the corpus is some 1300 syntax-only
    # compiles and 200 readings of a few seconds each, over the run's cores.
    "cost_s": 3600,
    "summary": "generated C++ and the headers it includes hold the C++ rule set (ADR 0236)",
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    # ESTIMATED: a unit of the scenario suite and its replay, as the gates that
    # build the same program. The one unit that includes every generated file is
    # the largest thing the reading compiles, and no run has measured it.
    "peak_gb": 8,
    "parallelism": PARALLELISM_COMPILE,
}
