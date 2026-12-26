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
    # Its trigger is what changes the answer of the commands its script runs,
    # derived from the script on every call ("What a gate's cargo commands
    # read" in tools/git-hooks/trigger_globs.py): for a `--workspace` command
    # with `--all-targets`, the second of its two, of every member the root
    # manifest lists, its sources with its tests, examples and benches, the
    # files each compiles in by path, and its build script with what that
    # reads. The first asks for some of the same targets and adds nothing (the
    # script says what it is for). A member the workspace gains is read on the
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
    # And what cargo reads for the same commands that changes no answer of them:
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
    # not hold the run's wait for a place on a machine, 1064s that day. Its
    # script ran one command then, and two since 2026-12-26.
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
    # Read off two runs of its unit on the eight cores it asks for
    # (PEAK_MEASURED in gate_registry.py). In the landing of 2026-12-25 it
    # needed 14,194 MB at its peak and was charged 15,851, pages the kernel can
    # take back among them; the run of 641s above had needed 14,642, before
    # sce-build was built without debug information. In the landing of
    # 2026-12-26 it needed 15.5 GB under the limit of sixteen this entry named.
    # Each of the three ran the one command its script held then.
    #
    # The script runs two since that day, to need less (it says how), and on two
    # cores they needed 11,078 and 8,558 MB (PEAK_MEASURED). That does not carry a
    # lower figure yet. The unit holds eight cores, where compiles that came one
    # after another on two can stand together: the generator's build and its plain
    # check, both in the first command, come to 14,642 MB, and the three largest
    # of the second to 14,051. So the figure stays the one command's until the need
    # of this unit on its eight cores is read, and is that reading with 2 GB above
    # it from then on (docs/adr/0196, the amendment of 2026-12-26 on this gate).
    #
    # The figure is the limit the unit is held to, and a unit that ends at the
    # figure declared for it is a red that is not run again (bx RFC 0027, 4.4.1
    # and 4.5), so the room above the need is part of it: 2.5 GB over the last
    # reading, where sixteen left half a gigabyte. The quarter bx asks above a
    # peak is its own, over what it has measured, and stops at this figure; what
    # it reserves beyond the figure is the share of the batch the unit runs in.
    #
    # The need grows with the compilers that run at once (`parallelism` below),
    # which decide what stands beside what, and with sce-build, whose library is
    # the largest compile of the workspace: as that crate grows, and at once if it
    # were built with debug information again (the root Cargo.toml says why it is
    # not). A need read above 17 GiB is the time to raise the figure, before a
    # landing is ended at it.
    "peak_gb": 18,
    "parallelism": PARALLELISM_COMPILE,
    # Its unit writes into `target/` alone, which cargo locks for the build: beside
    # another gate that builds there it waits, and reads nothing half written ("The
    # gates that run beside others on a machine" in gate_registry.py, which says
    # what to do where a landing shows the wait).
    "beside_others": {},
}
