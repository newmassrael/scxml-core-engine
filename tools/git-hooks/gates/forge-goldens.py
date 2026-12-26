# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `forge-goldens`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The goldens of tests/forge/expected, the oracles `forge_conformance` judges
# the generator by, still are what the generator writes: the test run as the
# bx action `regen-forge-goldens` runs it, in the profile `dev` too, without
# `UPDATE_GOLDEN`, so a golden the generator no longer writes fails it instead of
# being written again.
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
    "local": ["sce-build/tests/forge_conformance.rs"],
    "extra": [
        # The Gradle build of the Kotlin forge runtime's jar, which the
        # script makes first, since the test puts it on `kotlinc -cp` and a
        # landing counts a case that skips without it as could not run: the
        # build's settings and the files of every project it configures.
        "settings.gradle.kts", "build.gradle.kts", "gradle.properties",
        "gradlew", "gradle/**", "backends/kotlin/*/build.gradle.kts",
        # The trees `regen-trees` writes that the test compiles: the Rust
        # runtime's, which sce-build depends on, and the C runtime's and its
        # seams', which the C11 drivers include. The action leaves them out
        # of its inputs so that it is not in that action's chain (bx.toml,
        # "WHAT LOOKS LIKE A READ-AFTER-WRITE AND IS NOT ONE"); a gate is in
        # no chain, and its unit runs in a copy of its inputs, where the
        # compile needs them.
        "backends/rust/runtime/generated/**",
        "backends/c/runtime/include/sce/generated/**",
        "backends/c/runtime/seams/generated/**",
    ],
    # What cargo reads for the script's test beside all of that and that
    # changes no golden: the targets of every member of the workspace, which it
    # looks for to load it. Derived from the script's commands, joined to the
    # key and not to the trigger ("What a gate's cargo commands read" in
    # tools/git-hooks/trigger_globs.py): bx runs the unit in a copy of its
    # inputs, where a member with no target ends cargo before the test.
    "cargo_run_by": "scripts/gates/forge-goldens.sh",
    # Counted with `cargo tree`, with the test's dev-dependencies and without
    # (docs/adr/0196, the amendment on the profile of the goldens).
    "compiles_generator_apart": "the build of `codegen-build` leaves this "
                                "gate's test the small crates and not the "
                                "large one: both compile in the profile `dev`, "
                                "and 125 of the 141 crates built for the "
                                "target serve both, but the generator's own "
                                "library links six the test's "
                                "dev-dependencies ask for more features of, so "
                                "cargo compiles it again. As a dependency it "
                                "would add a second compile of that library, "
                                "and of the program, to this unit",
    "no_ci_reason": "hosted CI runs the same test inside the workspace "
                    "suite, rust-workspace-tests.yml, which gate "
                    "`workspace-tests` mirrors; this gate is that test "
                    "alone, which the landing queue judges",
    # 490.4 s, its unit in the landing of 2026-12-25, in a target directory of
    # its own: the Kotlin jar, the compile of the generator's library, its
    # program and the test, and the test.
    "cost_s": 490,
    "judged_over_ceiling": "the owner has the landing judge the goldens "
                           "(docs/adr/0196, the amendment of 2026-12-23): a "
                           "golden the generator no longer writes lands red "
                           "on main, and no follow-up commit repays it before "
                           "every landing after it is judged on a red base",
    "summary": "the forge goldens are what the generator writes",
    "cache": True,
    # It reads only tracked files and the toolchains bx.toml's platform
    # declares (cargo, g++, gcc, go, python3, java, kotlinc), and a landing
    # runs it with SCE_REQUIRE_TOOLS, where a case missing a tool or the jar
    # ends the gate as could not run.
    "kept_only_from_a_landing": "outside a landing a case of the test whose "
                                "compiler or the Kotlin jar is missing warns "
                                "and passes, so the pass rests on the "
                                "machine's toolchains",
    "inputs": INPUTS_ARE_TRIGGERS,
    "commits": [],
    # An estimate, as PEAK_GENERATOR_BUILD says of a gate that builds the
    # generator. The build and the test needed 7.5 GB on three cores
    # (docs/adr/0196, the amendment on the profile of the goldens); the unit, whose
    # cases start as many compilers at once as it has cores, was not read.
    "peak_gb": PEAK_GENERATOR_BUILD,
    "parallelism": PARALLELISM_COMPILE,
    # What its unit does that could write, and why no other unit on the machine
    # sees it ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "gradlew": "Gradle writes below the Kotlin projects, in directories no "
                   "other gate that runs beside others reads, and in its own "
                   "home, whose caches it locks for builds that run at once",
        "cargo test": "the cases write into directories of their own under the "
                      "temporary one, by the process, and what they compile goes "
                      "to target/sce_rustc_check, which no other gate that runs "
                      "beside others builds into",
    },
}
