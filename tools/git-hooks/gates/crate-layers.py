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
    # The checker run directly on a workstation read 2.1 to 3.6s over ten runs
    # (2026-12-26), 2.5 to 3.3s with the sources out of the page cache and 3.8s
    # at most of six side by side: one process on one core that cuts the 45 MB of
    # the crate's source into words and walks them. The first landing runs
    # replace the figure.
    "cost_s": 4,
    "summary": "no layer of the generator names one above it",
    "cache": True,
    # The reader and the file that says which module goes to which crate are the
    # workflow's filter's. The sources are derived from the crate's root file,
    # which layers.toml names as well ("What a reader of a crate's modules
    # opens" in trigger_globs.py): lib.rs names two modules of its unit tests in
    # sce-build/tests/common/ by path, and the reader holds a test to the layers
    # as it does the rest. `the-crate-layers-key-holds-what-its-reader-reads` in
    # the self-test runs the reader on a small tree and holds what it asks for
    # to what this entry derives there.
    "modules_followed_from": "sce-build/src/lib.rs",
    "inputs": INPUTS_ARE_TRIGGERS,
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    "at_submission": {
        "warm_s": 4,
        "why": "a branch and the map of the layers conflict in what they mean and "
               "in no line, so git joins them and no compiler asks: a landing of "
               "2026-12-26 brought a module nobody had placed, and the queue would "
               "have said so on the candidate",
    },
    # Its unit reads the sources, and its self-test writes a small crate into a
    # directory of tempfile's ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "tools/crate-layers/crate_layers.py":
            "it opens the sources to read them, and the small crate its self-test "
            "reads is written into a directory of tempfile's, which it alone has",
    },
}
