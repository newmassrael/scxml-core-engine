# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `formal-traces`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The recorded runs of the code under TLC, as docs/formal/traces.json declares
# them (docs/adr/0115, D4 and D8): each run accepted by the model it names, each
# altered run refused where it was altered, and each run TLC accepts validated
# again by Apalache over the behaviour TLC printed (docs/adr/0156, D17, item 16).
#
# `ci_only`: it needs Java, the pinned TLC and the pinned Apalache, which the
# push set's machine need not carry, and one Apalache validation takes longer
# than a push has for everything. The judge is `sce-codegen formal traces`
# (docs/adr/0146); the tools are installed by `sce-codegen formal install` and
# admitted by the digests the judge pins; the gate answers "could not run"
# where it has not.
{
    "workflows": ["formal-traces.yml"],
    "runner_workflow": True,
    # The judge is `target/debug/sce-codegen formal` (docs/adr/0146).
    "deps": ["codegen-build"],
    # Runs in the host image (tools/ci-images/host, docs/adr/0145): the JDK TLC
    # runs on, libxml2 the generator builds with, and curl and unzip, which
    # `sce-codegen formal install` fetches and unpacks the pinned tool with.
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # One part of the recorded runs when SCE_FORMAL_TRACES_SHARD names `k/N`
    # (`shard_runs` in sce-build/crates/formal/src/formal/traces.rs): a unit is every run of
    # one model under one of its configurations, each weighing one, so the
    # seven lanes' runs of a document are judged in one part, where each run of
    # a checker they ask alike is made once. A plan makes one unit per part
    # (`shard_count`), read from the lane's eight jobs, one per unit today.
    "shard_env": "SCE_FORMAL_TRACES_SHARD",
    # The judge, its pins and the reader of the run trace format are sce-build's
    # (docs/adr/0146); the runs and the models they are judged against are
    # docs/formal's.
    "extra": ["docs/formal/**", "sce-build/crates/formal/**", "sce-build/crates/facade/formal/**",
              "tools/formal/**", "sce-build/crates/emit/src/run_trace.rs",
              # The fixture of event runs (docs/adr/0211, D9), which the first
              # part judges whole: a model a person wrote, its maps and its runs.
              "sce-build/tests/fixtures/formal_events/**",
              # The suite of the test named in `ignored_tests` below, and
              # what runs it by name.
              "sce-build/tests/formal_judge.rs",
              "scripts/lib/ignored_tests.sh"],
    # The test marked `#[ignore]` that the first part runs by name with
    # `--ignored`: it judges the fixture of event runs with the pinned Java
    # runtime, TLC and Apalache this gate installs, which no Rust lane has.
    # The self-test (`ignored-tests-are-run`) holds it to being ignored in
    # its file, the file to this gate's triggers, and the script to naming it.
    "ignored_tests": {
        "sce-build/tests/formal_judge.rs": [
            "the_events_fixture_is_judged_as_declared_and_within_its_model",
        ],
    },
    "ci_only": "Each run TLC accepts is validated again by Apalache over the "
               "behaviour TLC printed: measured 2026-12-06 on a build machine, "
               "one document's run alone, from about 100 s (StaticOverflow) to "
               "1300 s (W3CTest570), six documents in all, where a push has five "
               "minutes for everything, on a machine with Java and the pinned TLC "
               "and Apalache, which the push set's machine need not carry. "
               "formal-traces.yml runs it in eight parts, one per model and "
               "configuration, on every change to a run, a model or its judge.",
    # Not timed as a gate yet: the sum of the upper figures of Apalache's
    # validation of one run of each document, measured 2026-12-06 on build
    # machines (Apalache 0.63.0), eight runs at a time on twelve cores:
    # W3CTest388 700 s beside another run (400 alone), W3CTest570 1300,
    # W3CTest403c 290, StaticOverflow 125, StaticWrappingCounter 407 and
    # StaticHostCall 210, about 3030 s, and the runs of TLC, a second or two
    # each, of which each part makes its own runs and their altered runs once.
    # The lanes' runs of a document ask the same runs of the checkers and are
    # judged in one part, so they add none. A unit of one part is its share;
    # the longest part, W3CTest570, is about 1300 s. Its first run reads it
    # (UNMEASURED_COST_CEILING in gate_registry.py). Nor is the first part's
    # build of sce-build's `formal_judge` suite and its one test by name, a
    # few runs of TLC and Apalache over a fixture of five runs.
    "cost_s": 3200,
    "summary": "recorded runs of the code under TLC and Apalache, with each altered run refused",
    # TLC explores the whole trace module, and the verdict is the state graph's,
    # so one input gives one answer; Apalache validates the one behaviour TLC
    # printed of it.
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    # The memory scripts/gates/formal-traces.sh gives the judge, 14000
    # megabytes, about 13 GiB, of which Apalache's heap is 8400. Measured
    # 2026-12-06 on build machines, one document's run alone: W3CTest570 held
    # about 6 GB resident, StaticWrappingCounter 4.5, W3CTest403c 3.4 and
    # StaticOverflow 2.5 to 3.2; W3CTest388 and StaticHostCall ran out of a
    # heap of 3600 megabytes (a total of 6000) and passed with 8400 (14000).
    "peak_gb": 14,
    # Apalache is one process whose solver keeps one core busy, and it is the
    # gate's time; the runs of TLC between its runs take a second or two
    # whatever their workers (`--workers` from `sce_build_jobs` in
    # scripts/gates/formal-traces.sh).
    "parallelism": PARALLELISM_SCRIPT,
}
