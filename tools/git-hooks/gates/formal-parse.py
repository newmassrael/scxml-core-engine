# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `formal-parse`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Every module the runs of formal-models read, read by SANY alone and no run
# made (`sce-codegen formal models --units parse`, docs/adr/0146, and
# `sce-codegen formal properties --parse` for each pair of documents of the
# properties fixture formal-models judges, docs/adr/0115, D15). formal-models
# is `ci_only`, audited after landing, and a module TLC cannot parse fails every
# run of it: Values.tla reached main so on 2026-12-04 and on 2026-12-08, and only
# hosted CI's run of main said so, as one red among the reds the lane already
# carried. Reading the modules is seconds, so a push judges it before landing.
# The same judgement types each module a run of Apalache checks with the
# pinned Apalache's type checker alone: formal-symbolic is `ci_only` too, and
# every symbolic run of it ended with the type checker's refusal of Values.tla
# (a status of 120) from 2026-12-11 until it was read.
{
    "workflows": ["formal-models.yml"],
    "runner_workflow": True,
    # The judge is `target/debug/sce-codegen formal` (docs/adr/0146).
    "deps": ["codegen-build"],
    # Runs in the host image (tools/ci-images/host, docs/adr/0145), as
    # formal-models does: libxml2 the generator builds with, and curl and unzip,
    # which `sce-codegen formal install` fetches and unpacks the pinned tools with.
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # What a run of formal-models reads of a module: the modules of docs/formal
    # and of the fixture manifests it judges, the documents of the properties
    # fixture the properties judge writes its modules of, and the semantics,
    # the runner and the pins of the judge (sce-build/src/formal). The gate
    # reads formal-models.sh too, for the pairs of documents that gate judges,
    # each of which it reads.
    "extra": ["docs/formal/**", "sce-build/src/formal/**",
              "sce-build/tests/fixtures/formal_consumer/**",
              "sce-build/tests/fixtures/formal_theorems/**",
              "sce-build/tests/fixtures/formal_houdini/**",
              "sce-build/tests/fixtures/formal_imports/**",
              "sce-build/tests/fixtures/formal_properties/**",
              "scripts/gates/formal-models.sh",
              # The suite of the test named in `ignored_tests` below, and
              # what runs it by name.
              "sce-build/tests/formal_judge.rs",
              "scripts/lib/ignored_tests.sh"],
    # The tests marked `#[ignore]` that this gate runs by name with
    # `--ignored`, by the file each is in: they need the pinned Java runtime,
    # TLC and Apalache, which no Rust lane has and this gate installs, so none
    # would run anywhere else. The registry's self-test
    # (`ignored-tests-are-run`) holds each to being ignored in its file, the
    # file to this gate's triggers, and the gate's script to naming it.
    "ignored_tests": {
        "sce-build/tests/formal_judge.rs": [
            # A generation that defines `Refines` twice, imitated, must be
            # refused by `formal properties --parse` though SANY ends 0.
            "a_generation_that_defines_refines_twice_is_refused_by_sany",
            # The pinned Apalache's type checker types Values.tla, and its
            # refusal of a fold step it cannot type is read as one.
            "apalache_types_the_values_and_refuses_a_fold_step_it_cannot_type",
        ],
    },
    # Not timed as a gate yet: SANY read the 82 modules of docs/formal, one
    # process each and eight at once, in 5 s on a developer's machine
    # (2026-12-09, TLC 1.7.4), and the fixtures hold a few modules each; the
    # tools are fetched once into the image's home. The properties fixture
    # adds 54 readings of its pairs of documents, each a process of the
    # generator and one SANY process for each root a run names, guessed at a
    # second or two each. The test it runs by name builds sce-build's
    # `formal_judge` suite in the image's kept target, which is nothing where
    # the suite is built and the time of a build of sce-build where a change
    # moved it: not in this figure, which 120s would put over PUSH_BUDGET_S.
    # The typing by Apalache's type checker adds a virtual machine of Apalache
    # for each module a run of Apalache checks, as many at once as the
    # readings: twelve in docs/formal (nine symbolic runs' modules, the three
    # models of an inductive invariant), and the Houdini fixture's. Snowcat's
    # pass took two to four seconds of a symbolic run on a hosted runner
    # (2026-12-13), after the virtual machine's start and the parse; not
    # timed alone, and not in this figure either.
    # Its first run reads what the gate takes (UNMEASURED_COST_CEILING in
    # gate_registry.py), and the budget then says whether it stays local.
    "cost_s": 60,
    "summary": "every TLA+ module the formal models and the properties judge read is parsed by SANY, and every module a run of Apalache checks is typed by its type checker",
    # SANY reads the staged modules and nothing else, with the tools the pins
    # in the tree admit, so one tree gives one answer.
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    # Read off its unit, which is the whole of what a run of it takes: the
    # build of the generator in its image, the build of sce-build's
    # `formal_judge` suite for the tests it runs by name, and eight virtual
    # machines of SANY at once, each given a share of the unit's memory
    # (`readers` and `memory_share` in sce-build/src/formal/models.rs).
    # MEASURED (bx peaks.tsv, the unit `formal-parse` of the set `prepush` on
    # one build machine, eight job slots, each run declared at 5): 12.8 GiB
    # committed (22.3 GiB memory.peak) on 2026-12-10, 14.1 (19.7) on
    # 2026-12-12, and on 2026-12-13 12.3 (13.1), 13.9 (18.8) and 13.6 (18.9).
    # Two runs on another machine the same day read 0.04 GiB, ending before
    # any build, and are not counted. Eighteen is the largest committed
    # reading, 14.1, with the quarter bx asks above a measured peak (bx RFC
    # 0010, 4.2), rounded up.
    # Until 2026-12-22 the figure was 5, the one of a gate that compiles.
    "peak_gb": 18,
    # One SANY process per module, as many at once as the unit's processors
    # (`--workers` from `sce_build_jobs` in scripts/gates/formal-parse.sh).
    "parallelism": PARALLELISM_COMPILE,
}
