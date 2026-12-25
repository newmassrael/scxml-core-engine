# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `generated-deterministic`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# What replaces `regen-reproduces` once nothing generated is committed
# (ADR 0097, section 5): every action of every declared tree run here
# from an empty cache and held against the fleet's entry of the same key.
# Declared, and in no plan, until bx's fleet cache exists
# (`nothing_to_judge_without` below); the half that needs no fleet (two runs
# on one machine) is a test of the workspace suite,
# `a_declared_tree_reproduces_its_committed_tree`.
{
    "local": ["tools/codegen/**", "stdlib/**"],
    # The generator that runs the actions is the one `codegen-build` leaves; the
    # comparer is a build of the same crate this gate makes itself.
    "deps": ["codegen-build"],
    "builds": ["sce-codegen"],
    "no_ci_reason": "it compares against the fleet's action cache, which no "
                    "hosted runner reaches (a site's REAPI instance, read "
                    "through `bx-fleet site-tunnel`), and which does not "
                    "exist until bx's fleet cache lands (ADR 0097, item 18 "
                    "of the amendment of 2026-11-16). Without one the gate has "
                    "nothing to judge and no plan holds it.",
    # What the fleet it compares with is named by, in a run of a plan as in a
    # run by hand. `SCE_FLEET_INSTANCE` names one instance of it and may be
    # absent, so the gate does not wait for it, and a unit is given it.
    "nothing_to_judge_without": {
        "SCE_FLEET_CACHE":
            "which names the fleet's action cache it compares each result with, "
            "and which no machine has until bx's fleet cache exists "
            "(docs/adr/0097, item 18)",
    },
    "caller_env": ["SCE_FLEET_CACHE", "SCE_FLEET_INSTANCE"],
    # The figures below are of two runs. `cost_s` is of the run that skipped:
    # 1s, the median of its last ten landing runs in the integrator's
    # timings.tsv (2026-11-28), when a plan still held the gate with nothing to
    # compare. No run that compares has been timed, since none can happen
    # before a fleet cache does. It builds the comparer in a target directory of
    # its own beside the generator it depends on, and runs every declared tree's
    # actions, about what `regen-reproduces` costs, which is `ci_only` for it;
    # the first one read says whether this gate fits a push.
    "cost_s": 1,
    "summary": "every action agrees with the fleet's entry of its key",
    "cache": False,
    "no_cache_reason": "its verdict is about the fleet's entries as they "
                       "are when it runs, which move without any commit",
    "inputs": None,
    "commits": [],
    # Both of the run that compares: it builds the comparer, the generator's
    # crate and one feature more, in a target of its own (`PEAK_GENERATOR_BUILD`
    # in gate_table.py).
    "peak_gb": PEAK_GENERATOR_BUILD,
    "parallelism": PARALLELISM_COMPILE,
    # Its unit is given the generator that runs the actions. The comparer has a
    # feature of its own, so it is still built here and the figures stay.
    "uses": {"sce-codegen": {}},
    # What its unit does that could write, and why no other unit on the machine
    # sees it ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "target/fleet-compare/debug/sce-codegen":
            "it runs the actions in a directory of its own under the temporary "
            "one, named by the process, and only reads the fleet's cache",
    },
}
