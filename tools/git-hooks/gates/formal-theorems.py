# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `formal-theorems`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The theorems of docs/formal/models.json proved by the pinned TLAPS for every
# size (docs/adr/0179), a manifest that declares none refused, and those it owes
# (written and never proved whole, docs/adr/0179, "Amended 2026-12-14") read by
# SANY and proved by no run. Before them, the
# fixture of the judge of theorems (sce-build/tests/fixtures/formal_theorems,
# docs/adr/0179 and docs/adr/0221) and the theorem of the Houdini fixture
# (sce-build/tests/fixtures/formal_houdini) proved, and the skeletons the judge prints
# read by SANY with `TLAPS.tla` beside them: the tests of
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
    # The judge (sce-build/crates/formal/src/formal), its pins and the installer
    # of TLAPS (tools/formal, install/tlapm-switch.export among them), the
    # manifest whose theorems it proves
    # and every module beside it (a theorem's model, its assumptions and its
    # lemmas, which the self-test reads from the manifest; a pathspec's `*`
    # crosses `/`, so the workflow's `paths:` spells the same set
    # `docs/formal/**/*.tla`), the fixtures the tests prove (of theorems, and
    # of Houdini, whose theorem rests on its recorded subset), the suite of the
    # tests named in `ignored_tests` below, and what runs them by name.
    "extra": ["docs/formal/models.json",
              "docs/formal/*.tla",
              "sce-build/crates/formal/**", "sce-build/crates/facade/formal/**",
              "tools/formal/**",
              "sce-build/tests/fixtures/formal_theorems/**",
              "sce-build/tests/fixtures/formal_houdini/**",
              "sce-build/tests/formal_judge.rs",
              "scripts/lib/ignored_tests.sh"],
    # The tests marked `#[ignore]` that this gate runs by name with
    # `--ignored`, by the file each is in: they need the pinned TLAPS (and
    # the pinned Java runtime and TLC, and Apalache's standard modules for the
    # Houdini fixture's theorem), which no Rust lane has. The self-test
    # (`ignored-tests-are-run`) holds each to being ignored in its file, the
    # file to this gate's triggers, and the script to naming it.
    "ignored_tests": {
        "sce-build/tests/formal_judge.rs": [
            "the_theorems_fixture_is_proved_and_needs_its_part",
            "every_printed_skeleton_is_parsed_by_sany",
            "the_work_z3_spends_is_reported_and_is_the_same_on_every_run",
            "the_theorem_by_parts_over_a_set_is_proved_within_its_budget",
            "the_houdini_fixtures_theorem_is_proved_and_needs_same",
            "an_owed_theorem_is_read_by_sany_and_proved_by_no_run",
            "an_owed_theorem_proved_whole_by_name_is_recorded_and_owed_no_more",
        ],
    },
    "ci_only": "TLAPS is built from its pinned source into the image's home, "
               "tens of minutes on a cold cache, and the push set's machine need "
               "not carry it, and the proof of docs/formal's theorems is tlapm "
               "over every action of each. formal-theorems.yml runs it on every "
               "change to a module, the manifest, the judge, its pins or the "
               "fixture of theorems, and once a week, with the build kept in its "
               "cache under a key of the pins and the discharges under a key of "
               "what they prove.",
    # Not timed as a gate yet: with TLAPS kept in the image's home, the build
    # of sce-build's `formal_judge` suite in the image's kept target and its
    # tests over the fixture, guessed at ten minutes, and the theorem of the
    # follower (docs/formal/EventJournal.tla): a module for each of its nine
    # actions, the base and the top, each of a cell per part (fourteen facts
    # of type, thirteen parts and three over a session), and the run without
    # its part, which proves every module again but the one it is refused in.
    # No machine has proved it whole; at z3's default bound of work and
    # several modules at once, guessed at twenty minutes more. Then the
    # theorem of Door's flat module (`DoorFlatProof`, docs/adr/0179), whose
    # one run by hand took 2,796 s with two tlapm at once (`--jobs 2 --memory
    # 16000`, 2026-12-07) and left 31 obligations unproved, and its run
    # without its part, as long again: two hours and five minutes in all. The
    # discharge cache keeps a module proved before. A cold cache adds TLAPS's
    # build. Its first run reads what the gate takes (UNMEASURED_COST_CEILING
    # in gate_registry.py).
    "cost_s": 7500,
    "summary": "the theorems of docs/formal and of the fixture proved by TLAPS, and the printed skeletons read by SANY",
    # TLAPS proves the skeletons the judge prints from the manifests, with the
    # tools the pins in the tree admit, and z3 is bounded by a count of its
    # work and no clock (docs/adr/0217), so one tree gives one answer.
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    # TLAPS's back ends (Isabelle, Z3, Zenon) run beside one another on the
    # obligations of one module; the build of TLAPS is OCaml's and Isabelle's.
    # The judge divides the memory it is given among the tlapm processes it
    # runs at once (`--memory auto`), so more of them share the same figure.
    # The run of `DoorFlatProof` above reached a resident size of 16.3 GB.
    "peak_gb": 16,
    # One tlapm per module, as many at once as the unit's processors
    # (`--jobs` from `sce_build_jobs` in scripts/gates/formal-theorems.sh),
    # and the build of the `formal_judge` suite before them.
    "parallelism": PARALLELISM_COMPILE,
}
