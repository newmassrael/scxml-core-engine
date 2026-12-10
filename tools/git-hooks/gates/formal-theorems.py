# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `formal-theorems`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The fixture of the judge of theorems (sce-build/tests/fixtures/formal_theorems,
# docs/adr/0179 and docs/adr/0221) proved by the pinned TLAPS, and the skeletons
# the judge prints read by SANY with `TLAPS.tla` beside them: the tests of
# sce-build/tests/formal_judge.rs that need TLAPS, which no other gate installs,
# run by name. formal-models judges the same fixture as a models manifest, its
# runs under TLC.
{
    "workflows": ["formal-theorems.yml"],
    "runner_workflow": True,
    # The tools are installed by `target/debug/sce-codegen formal install`
    # (docs/adr/0146).
    "deps": ["codegen-build"],
    # Runs in the host image (tools/ci-images/host, docs/adr/0145): the
    # toolchain TLAPS is built with and the system packages its build asks for
    # (group 10 of the Containerfile), and curl and unzip, which
    # `sce-codegen formal install` fetches and unpacks the pinned tools with.
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # The judge, its pins and the installer of TLAPS (sce-build/src/formal,
    # tlapm-switch.export among them), the fixture the tests prove, the suite
    # of the tests named in `ignored_tests` below, and what runs them by name.
    "extra": ["sce-build/src/formal/**",
              "sce-build/tests/fixtures/formal_theorems/**",
              "sce-build/tests/formal_judge.rs",
              "scripts/lib/ignored_tests.sh"],
    # The tests marked `#[ignore]` that this gate runs by name with
    # `--ignored`, by the file each is in: they need the pinned TLAPS (and
    # the pinned Java runtime and TLC), which no Rust lane has. The self-test
    # (`ignored-tests-are-run`) holds each to being ignored in its file, the
    # file to this gate's triggers, and the script to naming it.
    "ignored_tests": {
        "sce-build/tests/formal_judge.rs": [
            "the_theorems_fixture_is_proved_and_needs_its_part",
            "every_printed_skeleton_is_parsed_by_sany",
            "the_work_z3_spends_is_reported_and_is_the_same_on_every_run",
            "the_theorem_by_parts_over_a_set_is_proved_within_its_budget",
        ],
    },
    "ci_only": "TLAPS is built from its pinned source into the image's home, "
               "tens of minutes on a cold cache, and the push set's machine need "
               "not carry it. formal-theorems.yml runs it on every change to the "
               "judge, its pins or the fixture of theorems, with the build kept "
               "in its cache under a key of the pins.",
    # Not timed as a gate yet: with TLAPS kept in the image's home, the build
    # of sce-build's `formal_judge` suite in the image's kept target and two
    # tests, one fixture's theorem proved twice (the second from the discharge
    # cache) and a run without its part, its other theorem proved once with a
    # run without its part, and SANY over the modules of each skeleton in two
    # directories each, guessed at ten minutes. A cold cache adds TLAPS's
    # build. Its first run reads what the gate takes (UNMEASURED_COST_CEILING
    # in gate_registry.py).
    "cost_s": 600,
    "summary": "the fixture of theorems proved by TLAPS, and the printed skeletons read by SANY",
    # TLAPS proves the skeletons the judge prints from the fixture, with the
    # tools the pins in the tree admit, so one tree gives one answer.
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    # TLAPS's back ends (Isabelle, Z3, Zenon) run beside one another on the
    # obligations of one module; the build of TLAPS is OCaml's and Isabelle's.
    "peak_gb": 8,
    "parallelism": PARALLELISM_SCRIPT,
}
