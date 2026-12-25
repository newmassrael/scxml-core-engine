# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `workspace-compiles`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Every target of every member of the workspace compiles, judged once, on the
# candidate the landing queue lands. Commits that apply to one another cleanly
# need not compile together: one side calls what the other renamed, and git sees
# no conflict (15 errors in one stack of 2026-12-10). Until this gate the
# question was asked by a compile each session ran on its own branch before it
# submitted, of a tree nobody lands: the branch without the trees the queue
# derives, on a main that had moved by the time the queue took it. The queue
# asks it of the tree itself, after its derive (docs/adr/0196, the amendment of
# 2026-12-25). The lint of the same targets stays with hosted CI (`clippy`).
{
    # Its trigger is what changes the answer of the command its script runs,
    # derived from the script on every call ("What a gate's cargo commands
    # read" in tools/git-hooks/trigger_globs.py): for a `--workspace` command,
    # of every member the root manifest lists, its sources with its tests,
    # examples and benches, the files each compiles in by path, and its build
    # script with what that reads. A member the workspace gains is read on the
    # same commit, and a document selects the gate only where a crate compiles
    # it in or a build script reads it. A build script the derivation cannot
    # read makes it the whole tree, and `every-build-script-of-the-workspace-
    # is-read` in the self-test names the crate.
    "cargo_answered_by": "scripts/gates/workspace-compiles.sh",
    "local": [
        "scripts/gates/workspace-compiles.sh",
        # What every cargo command here answers by and no crate names: the
        # release that compiles it, and the flag that makes its warnings
        # errors. scripts/lib/workspace_features.sh, which decides the targets
        # that compile, is derived with the script that sources it.
        "rust-toolchain.toml", "scripts/lib/rust_warnings.sh",
    ],
    # And what cargo reads for the same command that changes no answer of it:
    # the listings by which it finds a member's targets. The key's alone.
    "cargo_run_by": "scripts/gates/workspace-compiles.sh",
    "no_ci_reason": "hosted CI compiles the same targets inside its lint of "
                    "them, clippy-check.yml, which gate `clippy` mirrors with "
                    "the same features (scripts/lib/workspace_features.sh); "
                    "this gate is that compile alone, which the landing queue "
                    "judges",
    # 641s: one run of this gate's unit through bx on 2026-12-25, from the
    # command's start to its end. It held eight cores and used 4.7 of them on
    # average, in a target directory of its own, with every file it opened
    # followed (`bx --checks prepush --learn`), which costs something. It does
    # not hold the run's wait for a place on a machine, 1064s that day.
    "cost_s": 641,
    "judged_over_ceiling": "a main that does not compile stops every branch "
                           "and every lane built on it, and no follow-up "
                           "commit repays that cheaply (docs/adr/0196, the "
                           "amendment of 2026-12-25)",
    "summary": "every target of the workspace compiles",
    # A compile of tracked files by the release rust-toolchain.toml pins, and
    # of the generator's bindings to the libxml2 bx.toml's platform declares.
    "cache": True,
    "inputs": INPUTS_ARE_TRIGGERS,
    "commits": [],
    # Read off the same run (PEAK_MEASURED in gate_registry.py): it needed
    # 14,993,869 KB at its peak, 14.3 GiB, and was charged 16,304,128 KB, 15.5
    # GiB, pages the kernel can take back among them. Eighteen is the need with
    # the quarter bx asks above a measured peak (bx RFC 0010, 4.2), rounded up.
    # One run, on the eight cores the unit asks for.
    "peak_gb": 18,
    "parallelism": PARALLELISM_COMPILE,
}
