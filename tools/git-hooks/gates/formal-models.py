# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `formal-models`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The TLA+ models of docs/formal under TLC, as docs/formal/models.json declares
# them (docs/adr/0115, D5). Nothing ran them before this gate.
#
# `ci_only`: the largest configuration is explored whole, which is minutes, and
# a push has five for everything. The judge is `sce-codegen formal models`
# (docs/adr/0146); TLC is installed by `sce-codegen formal install` and admitted
# by the digest the judge pins; the gate answers "could not run" where it has not.
{
    "workflows": ["formal-models.yml"],
    "runner_workflow": True,
    # The judge is `target/debug/sce-codegen formal` (docs/adr/0146).
    "deps": ["codegen-build"],
    # Runs in the host image (tools/ci-images/host, docs/adr/0145): the JDK TLC
    # runs on, libxml2 the generator builds with, and curl and unzip, which
    # `sce-codegen formal install` fetches and unpacks the pinned tool with.
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # Its runs are spread over the lane's three jobs when SCE_FORMAL_MODELS_SHARD
    # names `k/N` (`shard_runs` in sce-build/src/formal/models.rs): whole, they took
    # 1042 s on a hosted runner (job 138489726305). A plan makes one unit per
    # part (`shard_count`).
    "shard_env": "SCE_FORMAL_MODELS_SHARD",
    # The judge and its pins are sce-build's (docs/adr/0146), and the consumer
    # fixture is judged with this repository's models. The quantities judge
    # (docs/adr/0119, D4) writes the JANI model of W3C test 403c again from its
    # document and holds it to the committed one, so that document is read too.
    "extra": ["docs/formal/**", "sce-build/src/formal/**",
              "sce-build/tests/fixtures/formal_consumer/**",
              # The fixture of the judge of theorems (docs/adr/0179), whose
              # runs are judged as any models manifest's.
              "sce-build/tests/fixtures/formal_theorems/**",
              # The imports fixture (docs/adr/0220): two manifests, one of
              # which imports a module of the other.
              "sce-build/tests/fixtures/formal_imports/**",
              # The machine whose properties the gate judges, each form held and
              # each broken on purpose (docs/adr/0115, D15).
              "sce-build/tests/fixtures/formal_properties/**",
              "resources/403/**",
              # The suite of the tests named in `ignored_tests` below, and
              # what runs them by name (the deployment verdicts' unit test is
              # under sce-build/src/formal, above).
              "sce-build/tests/formal_judge.rs",
              "sce-build/tests/a_judgment_and_a_grandfather_list_are_written_by_the_generator.rs",
              "scripts/lib/ignored_tests.sh"],
    # The tests marked `#[ignore]` that the first part runs by name with
    # `--ignored`, by the file each is in: they need the pinned Java runtime,
    # TLC and Apalache this gate installs, which no Rust lane has. The
    # self-test (`ignored-tests-are-run`) holds each to being ignored in its
    # file, the file to this gate's triggers, and the script to naming it.
    "ignored_tests": {
        "sce-build/tests/formal_judge.rs": [
            "a_violation_among_several_properties_is_of_the_one_the_run_names",
            "the_houdini_fixture_records_its_fixed_point_and_needs_its_candidate",
            "every_printed_form_is_the_formula_it_means",
            "the_imports_fixture_refines_the_service_it_imports",
            # A unit named with --unit is judged alone (docs/adr/0226).
            "a_unit_named_is_the_only_unit_judged",
        ],
        "sce-build/src/formal/verdicts.rs": [
            "the_graph_of_the_states_decides_each_check_as_tlc_does",
            "each_verdict_of_a_judgement_is_tlcs_of_its_check_alone",
            # The fairness to the first send pending of each kind, judged
            # against the fairness to each send by its mark (docs/adr/0115,
            # the amendment of 2026-12-14): a test for each pair of a
            # properties document and an exploration, at the most delayed
            # sends the machine holds pending at once there.
            "owed_by_kind_as_by_mark_turnstile",
            "owed_by_kind_as_by_mark_turnstile_broken",
            "owed_by_kind_as_by_mark_turnstile_vacuous",
            "owed_by_kind_as_by_mark_turnstile_unreachable",
            "owed_by_kind_as_by_mark_turnstile_refines",
            "owed_by_kind_as_by_mark_turnstile_still_refines",
            "owed_by_kind_as_by_mark_turnstile_unpaid_refines",
            "owed_by_kind_as_by_mark_bounded_wait",
            "owed_by_kind_as_by_mark_bounded_wait_open",
            "owed_by_kind_as_by_mark_supply",
            "owed_by_kind_as_by_mark_supply_rearmed",
            "owed_by_kind_as_by_mark_pulse",
            "owed_by_kind_as_by_mark_timer_errors",
            "owed_by_kind_as_by_mark_internal_timer",
            "owed_by_kind_as_by_mark_internal_timer_external",
            "owed_by_kind_as_by_mark_deployed_delay",
            "owed_by_kind_as_by_mark_beacon",
            "owed_by_kind_as_by_mark_deployed_reads",
            "owed_by_kind_as_by_mark_cantp",
            "owed_by_kind_as_by_mark_cantp_relay",
            "owed_by_kind_as_by_mark_watch",
            "owed_by_kind_as_by_mark_watch_unarmed",
            "owed_by_kind_as_by_mark_watch_stale",
        ],
        "sce-build/src/formal/verdicts/deployment.rs": [
            "the_run_without_discarding_stale_frames_comes_back_as_document_lines",
        ],
        "sce-build/src/formal/tlc.rs": [
            "the_labelled_graph_is_the_graph_tlc_writes_whole",
            "the_graph_labelled_by_the_step_is_the_graph_of_the_module",
            "a_model_of_the_manifest_keeps_its_states_and_its_verdicts_under_its_labels",
            "the_pinned_tlc_is_read_by_the_codes_of_its_messages",
        ],
        "sce-build/tests/a_judgment_and_a_grandfather_list_are_written_by_the_generator.rs": [
            "the_lamps_obligations_are_discharged_and_judged_by_their_records",
            "a_recomputation_voids_the_record_whose_verdict_it_does_not_reach",
        ],
    },
    "ci_only": "Every model is explored whole (the largest, BroadcastLog, 15.4 million "
               "states), which takes minutes of a push that has five for everything. "
               "formal-models.yml runs it on every change to a model or its judge.",
    # The figure predates the first part's tests by name (`ignored_tests`):
    # the build of sce-build's `formal_judge` suite in the image's kept
    # target, and three tests over fixtures of a few states, one of them a
    # Houdini search under Apalache. Its next measurement reads them.
    "cost_s": 367,
    "summary": "TLA+ models under TLC, with every protocol part taken out in turn",
    # TLC explores every reachable state of a configuration, and the manifest
    # records the count, so one input gives one answer.
    "cache": True,
    # Keyed on the whole tree. Its judges alone read inside the triggers and
    # the runner's inputs (`bx --checks prepush --learn formal-models`, pc2,
    # 2026-11-24: 124 reads and 4 listings), but the first part also runs
    # sce-build's ignored tests (`ignored_tests`, run by name), and
    # `cargo test` compiles what no build of the generator does: the
    # dev-dependencies, and the library's test modules, whose compiled-in
    # files are anywhere in the tree, as doc-content's are, which runs that
    # suite and is keyed so as well.
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    "peak_gb": 8,
    # TLC runs as many workers as the unit is granted (`--workers` from
    # `sce_build_jobs` in scripts/gates/formal-models.sh), one run at a time.
    "parallelism": PARALLELISM_COMPILE,
}
