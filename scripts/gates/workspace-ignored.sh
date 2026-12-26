#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: workspace-ignored.yml
#
# The tests of the Rust workspace that no other lane runs. Those marked
# `#[ignore]` need what the workspace suite does not have, and each is run here
# by its name (scripts/lib/ignored_tests.sh), which the registry's
# `ignored_tests` names beside this gate:
#
# - the Zenoh binding across a real router, with upstream's client on both
#   machines (backends/rust/mesh/tests/zenoh_through_a_router.rs): the router
#   is upstream's zenohd, which the host image builds at the protocol version
#   the binding pins and names in ZENOH_ROUTER_BIN;
# - the server suite at the ten thousand sessions of its decision
#   (docs/adr/0107, D10), minutes where its default run of a thousand is
#   seconds;
# - the measurement of group commit (docs/SCE_SERVER_DEPLOY.md, section 3),
#   for its checks alone: every input answered, and no input costing more
#   than one transaction. Its numbers are read on the machine a server is
#   deployed to, never here;
# - the measuring tool of the collision rule's table, which prints how each
#   backend spells every declaring attribute: run so that the tool a row is
#   added with still runs.
#
# The unit tests of upstream's client (backends/rust/mesh/src/zenoh.rs) need no
# router and are not marked: they are here because the workspace suite builds
# the mesh with every feature it has but `zenoh`, and no other gate runs its
# tests with that one. The example `zenoh_probe` is built with them for the same
# reason.
#
# Runs in the host image. Without a router the gate could not run.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$(dirname "${BASH_SOURCE[0]}")/../lib/ignored_tests.sh"

router="${ZENOH_ROUTER_BIN:-zenohd}"
command -v "$router" >/dev/null \
    || sce_gate_cannot_run "no Zenoh router ($router): the host image builds upstream's zenohd and names it in ZENOH_ROUTER_BIN"

part_client() {
    sce_gate_step "the unit tests of the Zenoh binding's upstream client"
    client_log="$(mktemp)"
    sce_gate_on_exit "rm -f '$client_log'"
    sce_gate_tested --log "$client_log" -- \
        cargo test -p sce-rust-mesh --features zenoh,conformance --lib --example zenoh_probe \
            ${SCE_GATE_NO_FAIL_FAST:+--no-fail-fast} zenoh:: \
        || sce_gate_fail "the unit tests of the Zenoh binding's upstream client failed"
    # A filter that matches no test runs nothing and ends 0.
    grep -qE '^test result: ok\. [1-9][0-9]* passed' "$client_log" \
        || sce_gate_fail "no unit test of backends/rust/mesh/src/zenoh.rs ran (cargo test -p sce-rust-mesh --features zenoh,conformance --lib zenoh::)"
}

sce_gate_parts client

sce_gate_ignored_tests -p sce-rust-mesh --features zenoh,conformance --test zenoh_through_a_router -- \
    two_machines_meet_through_a_router_and_one_reaches_the_others_engine \
    two_machines_on_two_federated_routers_meet_as_if_on_one \
    a_device_that_was_away_catches_up_from_a_hub_that_stayed_up \
    a_machine_that_loses_its_session_comes_back_and_resyncs_through_a_router

sce_gate_ignored_tests -p sce-server-suite --test delayed_sends_survive_a_killed_server -- \
    ten_thousand_sessions_keep_their_delayed_sends_across_kills

sce_gate_ignored_tests -p sce-server-suite --test group_commit_throughput -- \
    group_commit_throughput

sce_gate_ignored_tests -p sce-build --features cli \
    --test a_forge_declaration_is_spelled_the_way_the_collision_rule_says -- \
    measure_the_spelling_of_every_declaring_attribute
