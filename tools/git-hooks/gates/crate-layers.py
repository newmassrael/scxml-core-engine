# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `crate-layers`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The generator is one crate that docs/adr/0245 cuts into layers, one landing
# after another. Until two layers are two crates nothing but this reads which
# of them may name the other: rustc takes any reference inside one crate, so a
# new one from a layer below to a layer above stays green everywhere and is
# found by whoever does the next cut.
#
# A gate and not a test of sce-build: a test would need the crate compiled,
# the most expensive one of the tree, to ask a question about its text.
{
    "workflows": ["crate-layers.yml"],
    "runner_workflow": True,
    # The checker run directly on a workstation read 8 to 11s over five runs
    # (2026-12-25), one process on one core, most of it reading the 45 MB of
    # the crate's source once. The first landing runs replace the figure.
    "cost_s": 11,
    "summary": "no layer of the generator names one above it",
    "cache": True,
    # The crate's Rust sources, the reader, and the file that says which module
    # goes to which crate: the reader opens nothing else, and the workflow's
    # filter names them.
    "inputs": INPUTS_ARE_TRIGGERS,
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    "not_at_submission":
        "it reads every Rust source of the generator, 45 MB in 8 to 11 s, where a "
        "gate asked at submission may take 5",
    # Its unit reads the sources, and its self-test writes a small crate into a
    # directory of tempfile's ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "tools/crate-layers/crate_layers.py":
            "it opens the sources to read them, and the small crate its self-test "
            "reads is written into a directory of tempfile's, which it alone has",
    },
}
