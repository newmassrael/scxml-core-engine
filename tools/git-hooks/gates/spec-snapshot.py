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
    # What the ledgers claim of those same trees, one gate each, which a commit and
    # a submission ask of the ledger they touch. A landing asked none of it: the one
    # gate that holds all the ledgers runs on hosted CI after it, and on 2026-12-27
    # main held a section of the mesh ledger with no code bound to it.
    #
    # They are dependencies so that a landing pays for no unit of theirs. A unit
    # waits for a machine before it runs: in the landing of item 1050 units that take
    # seconds waited 8 to 11 minutes, and all six together take 17 s of processor
    # time. Run in the unit of this gate they wait for nothing. Whatever selects one of them
    # selects this gate, whose trigger is every tree a ledger enrols, so none is
    # ever a unit of its own
    # (`a-touched-ledger-is-asked-and-costs-a-landing-no-unit` in the self-test).
    "deps": ["ledger-refs-bytesguard", "ledger-refs-mesh", "ledger-refs-scxml",
             "ledger-refs-synth", "ledger-refs-tosa", "ledger-refs-wire"],
    "summary": "spec snapshot integrity + verifies-catalog drift",
    # `check_spec_drift.py --mode integrity` is the offline mode: it hashes
    # the snapshot against its recorded provenance. The `upstream` mode,
    # which fetches the published specification, is not what this runs.
    "cache": True,
    # Keyed on its triggers: the workflow's filter, which names what the four
    # checks read of the tree beside the tooling (the specification snapshots
    # and their provenance, the tests' metadata and the headers whose existence
    # the scxml catalog records, the files the mesh catalog reads its markers
    # from, the two catalogs, `SCE_MESH.md` and the workflow whose pin the suite
    # reads), and the trees the ledgers enrol with each ledger's own directory
    # (`enrolled_by`), which hold what the tooling suite walks and every store
    # and source document it converts. Read off the script and the programs it
    # runs (2026-12-17):
    #   * `gen_verifies_catalog.py` lists `resources/` and asks, for every test
    #     with metadata there, whether `tests/w3c/aot_tests/Test<id>.h` exists;
    #     those headers are in the workflow's filter, since the catalog changes
    #     with them, and the listing is in `lists`;
    #   * `gen_mesh_verifies_catalog.py` lists the directory of each pattern of
    #     its `TEST_TREES`; a directory no tree of the triggers holds is in
    #     `lists`;
    #   * the tooling suite asks git for the tracked paths and keeps those under
    #     the trees a ledger enrols, and walks those trees; every one of them is
    #     a trigger (`every-enrolled-tree-triggers-the-gate-that-judges-it` in
    #     the self-test), so in the copy bx runs the unit in it finds what it
    #     finds in the checkout. A case whose program it does not find is
    #     skipped, and the pinned program is the machine's, outside the tree.
    # `the-spec-snapshot-key-holds-what-its-programs-read` in the self-test runs
    # each program the script runs by path under Python's audit hook and holds
    # what it opens and lists to the unit's inputs, and the files the catalogs
    # name with them. Until 2026-12-17 the key was the whole tree, and a pass
    # was lost at the next change of any tracked file.
    "inputs": INPUTS_ARE_TRIGGERS,
    "lists": [
        # What the case of the lockstep tooling lists to find the ledgers
        # (`docs/*/*/mnemosyne.toml`): a ledger new in one of these is in the key.
        "docs/",
        "docs/sce-ledger/",
        "docs/spec/",
        "resources/",
        "backends/rust/mesh/tests/",
        "backends/swift/mesh-wss/Tests/SceMeshWssTests/",
        "backends/swift/mesh/Tests/SceMeshTests/",
    ],
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    # What its unit does that could write, and why no other unit on the machine
    # sees it ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "tools/mnemosyne-adoption/check_spec_drift.py":
            "it hashes the snapshots and compares them with their record, and "
            "writes no file",
        "tools/mnemosyne-adoption/gen_verifies_catalog.py":
            "with --check it compares the catalog with the one it would write, "
            "and writes none",
        "tools/mnemosyne-adoption/gen_mesh_verifies_catalog.py":
            "with --check it compares the catalog with the one it would write, "
            "and writes none",
        "python3 -m unittest": "the cases write into temporary directories each "
                               "makes for itself, and only read the tree",
    },
}
