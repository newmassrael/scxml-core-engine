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
    # read" in tools/git-hooks/trigger_globs.py): for a `--workspace` command
    # with `--all-targets`, of every member the root manifest lists, its sources
    # with its tests, examples and benches, the files each compiles in by path,
    # and its build script with what that reads. A member the workspace gains is
    # read on the same commit, and a document selects the gate only where a crate
    # compiles it in or a build script reads it. A build script the derivation
    # cannot read makes it the whole tree, and `every-build-script-of-the-
    # workspace-is-read` in the self-test names the crate.
    "cargo_answered_by": "scripts/gates/workspace-compiles.sh",
    "local": [
        "scripts/gates/workspace-compiles.sh",
        # What every cargo command here answers by and no crate names: the
        # release that compiles it, and the setting that refuses its
        # warnings. scripts/lib/workspace_features.sh, which decides the targets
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
    # not hold the run's wait for a place on a machine, 1064s that day. One
    # command of its script compiled then, as it does now, and two and then three
    # from 2026-12-26 to 2026-12-28. The generator was one crate that day. The
    # second command compiles nothing and is not in the figure.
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
    # The largest reading of the one command, 10,570 MB for a whole run of it on
    # the eight cores it asks for (bx, 2026-12-28, scripts/measure_compile_peaks.py),
    # and 2 GB above it. The three commands before it needed 11,866 that day, and
    # one command with the generator a single crate 14,194 to 15,500
    # (PEAK_MEASURED in gate_registry.py).
    #
    # The room is part of the figure: it is the limit the unit is held to, and a
    # unit that ends at the figure declared for it is a red that is not run again
    # (bx RFC 0027, 4.4.1 and 4.5). The quarter bx asks above a peak is its own,
    # over what it has measured, and stops at this figure; what it reserves beyond
    # the figure is the share of the batch the unit runs in.
    #
    # What the reading does not bound is which compiles meet. The four largest that
    # could were the two checks of sce-rust-scenarios and the two of sce-gen-core,
    # one of each with its unit tests, 11,809 MB with each at its peak, and what is
    # compiled beside them comes on top. In the reading the first pair met. The
    # second of that pair is gone (docs/adr/0196, the last amendment of
    # 2026-12-28), and no reading was taken without it, so the figure stays.
    #
    # The need grows with the compilers that run at once (`parallelism` below),
    # which decide what stands beside what, with sce-rust-scenarios, and with
    # sce-gen-core, the generator's core, whose library is the largest compile of
    # the workspace beside it: as those crates grow, and at once if the generator
    # were built with debug information again (the root Cargo.toml says why it is
    # not). A need read above 12 GiB is the time to look at what stands at its peak,
    # before a landing is ended at the figure.
    "peak_gb": 13,
    "parallelism": PARALLELISM_COMPILE,
    # Its unit writes into `target/` alone, which cargo locks for the build: beside
    # another gate that builds there it waits, and reads nothing half written ("The
    # gates that run beside others on a machine" in gate_registry.py, which says
    # what to do where a landing shows the wait).
    "beside_others": {},
}
