# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `repository-checks`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Tests of `sce-repository-tests` a landing asks (docs/adr/0196, the amendment of
# 2026-12-27 on them). Hosted CI runs each as well, hours after the landing. These
# are the ones that take seconds and link nothing of the generator.
#
# ONE MORE BELONGS HERE. `no_file_keeps_a_copy_of_the_w3c_registry` (3 s, every
# tracked file) stands in `sce-build` for one name: it blanks comments with the
# generator's lexer, `sce_build::template_lexing`. docs/adr/0245 puts that module
# and `language` into the crate `text`, the first of its steps. Whoever cuts it
# moves the test to `sce-repository-tests/tests`, linked with that crate, and adds
# `--test no_file_keeps_a_copy_of_the_w3c_registry` to this gate's script.
{
    # Every path, because the paths that can change an answer are named by data and
    # not by the tests. A binding in a ledger's store names any file, a row of
    # the decision ledger any tracked path as its evidence or as one that must be
    # gone, and two sweeps read every C++ and every Kotlin file git tracks. A list
    # written here would be a second copy of that, and an edit outside it would
    # land unasked.
    "local": ["**"],
    "no_ci_reason": "hosted CI runs the same tests inside larger suites: "
                    "`lowering_decision_ledger` in tree-hygiene.yml, which gate "
                    "`tree-hygiene` mirrors, and all three in "
                    "rust-workspace-tests.yml, which gate `workspace-tests` "
                    "mirrors; this gate is those tests alone, which the landing "
                    "queue judges",
    # ESTIMATED for the landing queue's seat, which the budget bounds ("The push
    # budget" in gate_registry.py): the build, 24 s with 42 of its 49 compiles from
    # the compile cache, and the three tests, 15 s, read off one run of them through
    # bx with one job at a time on 2026-12-27. That run held its place on the machine
    # for 299 s and nothing in its log says what the other 260 s were, at a fifth of
    # a core. The gate's first run in the queue replaces the figure, and one above
    # 85 s does not fit the budget.
    "cost_s": 40,
    "summary": "the ledgers and the backend decisions hold to the tree",
    # It reads HEAD's history: `lowering_decision_ledger` asks git whether each
    # pinned commit is an object, an ancestor of HEAD and holds the paths it names.
    # So the unit carries HEAD's id and is keyed on the whole tree.
    "cache": True,
    "inputs": None,
    "commits": ["HEAD"],
    # An estimate: that run needed 0.7 GB with one compile at a time, and the unit
    # may start eight.
    "peak_gb": 3,
    "parallelism": PARALLELISM_COMPILE,
    # What its unit does that could write, and why no other unit on the machine
    # sees it ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "cargo test": "the three tests read the tree and ask git, and write "
                      "nothing; what cargo builds goes into target/repository-checks, "
                      "which no other gate builds into",
    },
}
