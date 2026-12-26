# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `cpp-rule-set-text`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# docs/adr/0236, D1 and D6 with its amendment of 2026-12-26: the classes of the
# C++ rule set that a header's text shows, a `#pragma`, a missing include guard
# and an `#include` after code. It needs no compiler, so a landing judges it: a
# header that gains one is a header a later step writes again.
{
    "workflows": ["cpp-rule-set-text.yml"],
    "runner_workflow": True,
    # ESTIMATED for the landing queue's seat, which the budget bounds ("The push
    # budget" in gate_registry.py): it took 2.0s on a developer's tree
    # (2026-12-26), and `http-endpoint-ssot`, a search of the same tree, reads
    # 0.2s there and 8 in the queue. Its first run in the queue reads it.
    "cost_s": 8,
    "summary": "no header of the C++ rule set gains a pragma, loses its guard or includes after code",
    "cache": True,
    # The program whose verdict this is, and whose `reads()` says what a run of
    # it and of its cases reads: the printers whose text names the headers, the
    # headers, the goldens, and its own directory. It lists no other, so it
    # answers in bx's copy of them as in the checkout. The self-test of the
    # registry asks the whole tree for a header a printer names outside them.
    "reads_declared_by": "tools/cpp-rule-set/text_classes.py",
    # Wider than the trigger by the goldens of the other languages: a directory
    # is what a program can name. Not yet read off a `bx --checks prepush
    # --learn` of this gate.
    "inputs": INPUTS_ARE_READS,
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    # Asked as an item is submitted ("The gates asked as an item is submitted"
    # in gate_registry.py). `warm_s` is the run of 2026-12-26 above, its cases
    # and its reading of 355 headers.
    "at_submission": {
        "warm_s": 2.0,
        "why": "a search of a few hundred headers; a branch cut before a header was "
               "cleared brings its finding back, and the queue would say so a round later",
        "derived": "it reads authored headers, printers and goldens, and none of them "
                   "is written by the derive",
    },
    # What its unit runs that could write, and why no other unit on the machine
    # sees it ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "tools/cpp-rule-set/test_text_classes.py":
            "its cases are texts it holds itself, and it writes no file",
        "tools/cpp-rule-set/text_classes.py":
            "it reads the tree and prints; it writes the baseline where "
            "`--write-baseline` asks for it, which the gate does not",
    },
}
