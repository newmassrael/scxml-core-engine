# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `ledger-source-lockstep`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Nothing else judged this before a landing. The citation gate reads the stores and
# no document, so it is green over a ledger that lacks a chapter until something
# cites the chapter; the tooling suite of `spec-snapshot` compared the two, at the
# end of a gate too slow to be asked of a commit.
{
    "workflows": ["spec-snapshot-drift.yml"],
    "runner_workflow": True,
    # ESTIMATED for the landing queue's seat, which the budget bounds ("The push
    # budget" in gate_registry.py): it took 0.11 to 0.21 s on a developer's tree
    # (2026-12-27), and `web-vendor-licenses`, which takes under a second there,
    # reads 2 in the queue. Its first run in the queue reads it.
    "cost_s": 2,
    "summary": "every design ledger holds the sections of its document",
    "cache": True,
    # The program whose verdict this is, and whose `reads()` gives the document and
    # the store of each ledger in its table. The converters are the modules it
    # imports. The self-test of the registry holds what a run opens to these, and
    # the workflow's `paths:`, written by hand, to the same.
    "reads_declared_by": "tools/mnemosyne-adoption/ledger_source_lockstep.py",
    "inputs": INPUTS_ARE_READS,
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    # Asked as an item is submitted, and of what a commit stages ("The gates asked
    # as an item is submitted" in gate_registry.py). `warm_s` is the next tenth
    # above the slowest of the three runs above.
    "at_submission": {
        "warm_s": 0.3,
        "why": "a heading and the store it is entered into belong in one commit, and "
               "the commit that writes the heading is where both are at hand",
    },
    # What its unit runs that could write, and why no other unit on the machine
    # sees it ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "tools/mnemosyne-adoption/ledger_source_lockstep.py":
            "it reads the documents and the stores and prints; what writes a store "
            "is apply_source_headings.py, which the gate does not run",
    },
}
