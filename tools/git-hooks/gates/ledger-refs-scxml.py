# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `ledger-refs-scxml`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
{
    # What selects it and what its key holds, both derived from this ledger ("A
    # ledger, and what of the tree it speaks of" in trigger_globs.py).
    "ledger": "docs/spec/scxml",
    "inputs": INPUTS_ARE_READS,
    # A dependency of `spec-snapshot`, whose entry says why: the two are one unit of
    # a landing, and hosted CI runs both where it runs that gate.
    "no_ci_reason": "spec-snapshot-drift.yml runs it with `spec-snapshot`, which "
                    "depends on it, and spec-citations.yml asks the same of every "
                    "ledger in `ledger-citations`",
    # ESTIMATED for the landing queue's seat, which the budget bounds ("The push
    # budget" in gate_registry.py), from 4.5 s of processor time on a loaded
    # workstation (2026-12-27). Its first run in the queue reads it.
    "cost_s": 6,
    "summary": "the scxml ledger's bindings and the tree's cites agree",
    "cache": True,
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    # `warm_s` is that processor time, rounded up.
    "at_submission": {
        "warm_s": 4.5,
        "why": "a section entered with nothing bound to it, and a binding whose file "
               "cites no such section, are refused by the validator alone, and the "
               "commit that writes one is where the file and its section are at hand",
        "derived": "one derived file stands in a tree this ledger enrols, the C "
                   "header of error_reason.scxml, and neither that document nor "
                   "what is written from it cites a section",
    },
    # Nothing its unit runs writes ("The gates that run beside others on a machine"
    # in gate_registry.py).
    "beside_others": {},
}
