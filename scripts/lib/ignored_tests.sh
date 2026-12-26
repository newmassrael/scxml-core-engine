#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The tests marked `#[ignore]`, run by name in the gate that has what they
# need. A test is ignored because it needs what no Rust lane has: a tool only
# one gate installs or carries in its image, or minutes the suites cannot
# spend. Every `cargo test` that does not ask for it skips it, and a skip
# reads as a pass, so the one gate that has what it needs runs it here by its
# name. The registry names it beside that gate (`ignored_tests` in the
# gate's entry under tools/git-hooks/gates), and its self-test
# (tools/git-hooks/gate_registry.py) refuses a test marked `#[ignore]` that
# no gate names or that gives no reason (`every-ignored-test-is-named`), a
# name that is no ignored test, and a gate whose script does not run what it
# names (`ignored-tests-are-run`).
#
# Sourced by a gate script after scripts/gates/lib.sh, whose functions it
# calls:
#
#     sce_gate_ignored_tests <cargo test arguments> -- <test name>...
#
# Each test is run alone, with `--exact`, and must be the one test that run
# passes: libtest reads a name as a filter, and a name that matches no test
# runs nothing and ends 0, so a test renamed or moved would pass here unseen.
# Each is a part of its gate (`sce_gate_part`), so a hosted run says which of
# them fail and not the first alone.

sce_gate_ignored_tests() {
    local -a cargo_args=()
    local name
    while (( $# )) && [[ "$1" != -- ]]; do
        cargo_args+=("$1")
        shift
    done
    (( $# )) || sce_gate_cannot_run "sce_gate_ignored_tests: no -- before the names of the tests"
    shift
    (( $# )) || sce_gate_cannot_run "sce_gate_ignored_tests: no test named after --"
    for name in "$@"; do
        sce_gate_part "$name" _sce_gate_ignored_test "$name" "${cargo_args[@]}"
    done
}

# _sce_gate_ignored_test <test name> <cargo test arguments>
_sce_gate_ignored_test() {
    local name="$1" log result passed
    shift
    sce_gate_step "the ignored test $name"
    log="$(mktemp)"
    sce_gate_on_exit "rm -f '$log'"
    sce_gate_tested --log "$log" -- \
        cargo test "$@" -- --ignored --exact "$name" \
        || sce_gate_fail "$name failed: cargo test $* -- --ignored --exact $name"
    result="$(grep -E '^test result: ' "$log" | tail -1 || true)"
    passed="$(sed -nE 's/.* ([0-9]+) passed;.*/\1/p' <<<"$result")"
    [[ "$passed" == 1 ]] \
        || sce_gate_fail "libtest ran ${passed:-no} test(s) named $name (cargo test $*), and must run it once"
}
