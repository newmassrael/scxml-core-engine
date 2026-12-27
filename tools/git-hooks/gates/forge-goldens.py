# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `forge-goldens`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The goldens of tests/forge/expected, the oracles `forge_goldens` judges the
# generator by, still are what the generator writes: the test run as the bx
# action `regen-forge-goldens` runs it, in the profile `dev` too, without
# `UPDATE_GOLDEN`, so a golden the generator no longer writes fails it instead of
# being written again.
# It compares and compiles none of them. That a golden compiles is judged by
# `forge_conformance` of sce-build, in the workspace suite on hosted CI, and by
# the author who moved it (docs/adr/0196, the amendment of 2026-12-28).
# The action is no step of the landing queue's derive, since a golden the
# queue wrote would be one no review read (bx.toml `[land]`, docs/adr/0097),
# and before this gate nothing the queue ran read them either: the workspace
# suite that holds the same test is `ci_only`, so a golden the generator no
# longer writes could land and only hosted CI would find it, after. The queue
# judges them here (docs/adr/0196, the amendment of 2026-12-23).
{
    # Its trigger is what the action declares it reads and writes, read from
    # bx.toml on every call ("The oracles an action writes, judged by a gate"
    # in tools/git-hooks/trigger_globs.py): the one list of what the test
    # reads, so a pattern the action gains selects this gate on the same
    # commit. `a-gate-judges-the-oracles-an-action-writes` in the self-test
    # holds the pairing.
    "oracles_written_by": "regen-forge-goldens",
    "extra": [
        # The tree `regen-trees` writes that the test compiles: the Rust
        # runtime's, which sce-build depends on. The action leaves it out of
        # its inputs so that it is not in that action's chain (bx.toml,
        # "WHAT LOOKS LIKE A READ-AFTER-WRITE AND IS NOT ONE"); a gate is in
        # no chain, and its unit runs in a copy of its inputs, where the
        # compile needs it.
        "backends/rust/runtime/generated/**",
    ],
    # What cargo reads for the script's commands beside all of that and that
    # changes no golden: the targets of every member of the workspace, which it
    # looks for to load it. Derived from the script's commands, joined to the
    # key and not to the trigger ("What a gate's cargo commands read" in
    # tools/git-hooks/trigger_globs.py): bx runs the unit in a copy of its
    # inputs, where a member with no target ends cargo before the test.
    "cargo_run_by": "scripts/gates/forge-goldens.sh",
    "compiles_generator_apart": "the test calls the generator's library, which "
                                "no program hands it. In a landing "
                                "`codegen-build` is given the program and "
                                "builds none, so as a dependency it would leave "
                                "this unit no library to take",
    "no_ci_reason": "hosted CI runs the same test inside the workspace "
                    "suite, rust-workspace-tests.yml, which gate "
                    "`workspace-tests` mirrors; this gate is that test "
                    "alone, which the landing queue judges",
    # An estimate until a landing has run it: the unit of `codegen-build` took
    # 228.7 s in the landing of 2026-12-25, a compile of the generator from
    # nothing, and the cases that compare are the short part. Its first run
    # reads it (UNMEASURED_COST_CEILING in gate_registry.py).
    "cost_s": 240,
    "judged_over_ceiling": "the owner has the landing judge the goldens "
                           "(docs/adr/0196, the amendment of 2026-12-23): a "
                           "golden the generator no longer writes lands red "
                           "on main, and no follow-up commit repays it before "
                           "every landing after it is judged on a red base",
    "summary": "the forge goldens are what the generator writes",
    "cache": True,
    "inputs": INPUTS_ARE_TRIGGERS,
    "commits": [],
    # The compile of the generator, which nothing after it comes near: the test
    # compares texts in one process.
    "peak_gb": PEAK_GENERATOR_BUILD,
    "parallelism": PARALLELISM_COMPILE,
    # What its unit does that could write, and why no other unit on the machine
    # sees it ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "cargo test": "its cases read the goldens and write nothing: only a "
                      "run with UPDATE_GOLDEN set writes, and that is the "
                      "action's",
    },
}
