# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `spec-snapshot`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The gate whose absence let a stale verifies-catalog reach CI red:
# `ledger-citations` runs mnemosyne-cli, this workflow runs a separate
# python generator, and the hook mirrored only the first.
{
    "workflows": ["spec-snapshot-drift.yml"],
    "runner_workflow": True,
    # 25s where the landing queue judges it: the median of its last ten
    # landing runs in the integrator's timings.tsv (2026-11-28), the seat the
    # budget bounds ("The push budget" in gate_registry.py). It read
    # 13s warm on a developer's tree.
    "cost_s": 25,
    # Its tooling suite judges the citations of every tree the ledgers
    # enrol, so those trees are its trigger, derived from the ledgers'
    # configs (`enrolled_by`, see `enrolled_globs`) and never listed here.
    # Until 2026-11-09 the trigger was the workflow's filter alone, and
    # bx-fleet check learn found it reading 1072 files that filter did not
    # name. The workflow's own `paths:` cannot derive, so CI starts this
    # lane for fewer paths than a push selects it for.
    "enrolled_by": "docs/*/*/mnemosyne.toml",
    "summary": "spec snapshot integrity + verifies-catalog drift",
    # `check_spec_drift.py --mode integrity` is the offline mode: it hashes
    # the snapshot against its recorded provenance. The `upstream` mode,
    # which fetches the published specification, is not what this runs.
    "cache": True,
    # The whole tree, and it stays so until what it reads can be derived:
    # its triggers are not its reads, and nothing it runs says them.
    #   * `gen_verifies_catalog.py` asks, for every test `resources/` holds
    #     metadata of, whether `tests/w3c/aot_tests/Test<id>.h` exists.
    #     No trigger names those headers, so a copy of the triggers has
    #     none of them and the catalog reads as stale there;
    #   * the two catalog generators list directories no pattern gives
    #     (`resources/`, and each tree `TEST_TREES` globs), and the
    #     tooling suite walks every path a ledger enrols through git;
    #   * the suite runs a pinned binary from outside the tree and skips a
    #     case whose file is absent, so in a copy that lacks the file the
    #     case passes unrun, and only bx's trace of the probe refuses it.
    # `check learn` read 1734 paths and 101 listings of it (2026-11-24).
    "inputs": None,
    "whole_tree": "walks-the-tree",
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
}
