# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `workspace-ignored`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The tests of the Rust workspace marked `#[ignore]` that need what the
# workspace suite does not have, run by name (scripts/gates/workspace-ignored.sh
# says what each needs): the Zenoh binding across upstream's router, which the
# host image builds; the server suite at ten thousand sessions; the measurement
# of group commit, for its checks; the measuring tool of the collision rule. And
# the unit tests of the binding's upstream client, and its probe, which no other
# gate builds.
{
    "workflows": ["workspace-ignored.yml"],
    "runner_workflow": True,
    # Runs in the host image (tools/ci-images/host, docs/adr/0145), which
    # builds upstream's zenohd at the protocol version the binding pins and
    # names it in ZENOH_ROUTER_BIN.
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # The suites of the tests named in `ignored_tests` below, the client whose
    # unit tests run beside them, and what runs them by name.
    "extra": ["backends/rust/mesh/src/zenoh.rs",
              "backends/rust/mesh/examples/zenoh_probe.rs",
              "backends/rust/mesh/tests/zenoh_through_a_router.rs",
              "tests/server/tests/delayed_sends_survive_a_killed_server.rs",
              "tests/server/tests/group_commit_throughput.rs",
              "sce-build/tests/a_forge_declaration_is_spelled_the_way_the_collision_rule_says.rs",
              "scripts/lib/ignored_tests.sh"],
    # The tests marked `#[ignore]` that this gate runs by name with
    # `--ignored`, by the file each is in. The self-test
    # (`ignored-tests-are-run`) holds each to being ignored in its file, the
    # file to this gate's triggers, and the script to naming it.
    "ignored_tests": {
        "backends/rust/mesh/tests/zenoh_through_a_router.rs": [
            "two_machines_meet_through_a_router_and_one_reaches_the_others_engine",
            "two_machines_on_two_federated_routers_meet_as_if_on_one",
            "a_device_that_was_away_catches_up_from_a_hub_that_stayed_up",
            "a_machine_that_loses_its_session_comes_back_and_resyncs_through_a_router",
        ],
        "tests/server/tests/delayed_sends_survive_a_killed_server.rs": [
            "ten_thousand_sessions_keep_their_delayed_sends_across_kills",
        ],
        "tests/server/tests/group_commit_throughput.rs": [
            "group_commit_throughput",
        ],
        "sce-build/tests/a_forge_declaration_is_spelled_the_way_the_collision_rule_says.rs": [
            "measure_the_spelling_of_every_declaring_attribute",
        ],
    },
    "ci_only": "the server suite at ten thousand sessions takes minutes, and the "
               "Zenoh binding is built with upstream's client, where a push has "
               "five minutes for everything; the router is the host image's. "
               "workspace-ignored.yml runs it on every change to what the tests "
               "are about and once a week.",
    # Not timed as a gate yet: the builds of the Zenoh binding with upstream's
    # client, of the server suite and of sce-build's suite of the collision
    # rule, then the server at ten thousand sessions, guessed at half an hour.
    # Its first run reads what the gate takes (UNMEASURED_COST_CEILING in
    # gate_registry.py).
    "cost_s": 1800,
    "summary": "the workspace's tests marked #[ignore], run by name where what they need is",
    "cache": False,
    "no_cache_reason": "its weekly run judges what its triggers do not name (the "
                       "crates the tests compile beyond them), so a verdict kept "
                       "by its triggers would answer that run without running it",
    "inputs": None,
    "commits": [],
    # The server at ten thousand sessions, its store and the client beside it,
    # and the builds before them.
    "peak_gb": 6,
    "parallelism": PARALLELISM_COMPILE,
}
