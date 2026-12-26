# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `codegen-build`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Prerequisite, not a gate: several gates execute target/debug/sce-codegen.
# Run for the ones of them that are run, and in a landing for nothing else
# ("A prerequisite is run for the gates that need it" in
# tools/git-hooks/gate_registry.py).
{
    # What a cargo build of the generator reads, derived (see "What a
    # build reads"): the workspace manifests, `sce-build` and its path
    # dependencies, the generator witness and its compiled-in files.
    "builds": ["sce-codegen"],
    "no_ci_reason": "not a check — it produces the binary other gates "
                    "run. CI builds it per workflow that needs it "
                    "(`debug_only_codegen_builds_drop_the_stale_release_binary` "
                    "counts those steps), so there is no verdict here "
                    "for a workflow to mirror.",
    # What judges each thing it does, in a landing that runs it for no gate.
    # The second is the action of bx.toml that makes the generator the queue's
    # derive and every unit of the landing are given, and the third is what that
    # leaves: no unit of a landing is without one, so this gate's own command is
    # run by none.
    "judged_by": {
        "forge-goldens": "that the generator compiles and links with its "
                         "command line, and that the program names no path of "
                         "the machine that built it: its cargo test builds "
                         "the program in the profile `test`, with the features "
                         "the dev-dependencies add",
        "sce-codegen": "that it compiles with the features its own manifest "
                       "asks for, before the judge starts",
        "nl-ir-closure": "the same after the landing, by the command of this "
                         "gate's own script",
    },
    # Never `ci_only`, however expensive it gets: a landing runs it for each
    # gate it judges that executes its binary.
    #
    # A CONDITIONAL cost, and the reason `cost_s_no_op` exists.
    #
    # Reached through `deps` on a tree whose `sce-build/**` has not
    # moved, cargo finds nothing to do: six runs on 2026-09-02 read
    # 0.099 0.100 0.087 [0.153] 0.107 0.111, the bracketed one queued
    # behind the cargo lock and discarded. That is `cost_s_no_op`.
    #
    # Where its OWN triggers are reached, it rebuilds, and those triggers are
    # exactly `sce-build/**` and the manifests below. Three runs after
    # `touch sce-build/src/lib.rs` read 7.254 7.960 7.136 — one crate
    # recompiling. A `Cargo.lock` move rebuilds the dependency tree
    # instead, read at 24.6s by 2026-08-09 in a tree the clippy and
    # workspace runs had warmed. The budget bounds the WORST case, so
    # `cost_s` is that one.
    #
    # ⚠ 25 is pace-normalised — quoted from that reading, not timed here,
    # and low: a job of hosted run 51852823632 whose compile cache did not
    # hold the generator took 288s. `cargo clean` would be needed to
    # reproduce it and this machine's target/ is shared with sibling
    # sessions. That is why this slug is
    # back in PACE_NORMALISED after a round that wrongly emptied it:
    # declaring the 0.111 alone left PUSH_BUDGET_S blind to tens of
    # seconds on precisely the pushes that select this gate.
    "cost_s": 25,
    "cost_s_no_op": 0.111,
    "summary": "build target/debug/sce-codegen",
    "cache": True,
    # Keyed on its triggers, which are what the build compiles, and on
    # what cargo reads beside them to load the workspace and fingerprint
    # the generator's build script (`gate_reads`, "What a build reads
    # that does not select it"). Read off `bx --checks prepush --learn`
    # of `forge-c11` and `forge-cpp` (2026-11-24), whose units run it.
    # The schemas that script embeds are compiled in, and so among the
    # triggers: it has read them since 2026-11-29, and a landing of
    # 2026-12-08 found `schemas/sce-forge.xsd` outside this key.
    "inputs": INPUTS_ARE_TRIGGERS,
    "commits": [],
    # A cold build of the generator, which every gate that depends on this one
    # asks for as well (`PEAK_GENERATOR_BUILD` in gate_table.py says what it
    # was read off).
    "peak_gb": PEAK_GENERATOR_BUILD,
    "parallelism": PARALLELISM_COMPILE,
    # In a unit that is given the generator it builds none, and asks the given
    # one whether it was built from the tree, which hashes the files the witness
    # names. Not timed yet; its first run in such a unit reads both figures.
    "uses": {
        "sce-codegen": {
            "cost_s": 1,
            "peak_gb": 1,
            "parallelism": PARALLELISM_SCRIPT,
        },
    },
    # A unit of it is given the generator, builds none and writes nothing ("The
    # gates that run beside others on a machine" in gate_registry.py). One that
    # built it could replace the program `forge-goldens` is running.
    "beside_others": {},
}
