#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: w3c-tests.yml
#
# The Go AOT conformance arm: 202 W3C cases plus the integration fixtures.
#
# The generated suite is not committed — `generate-w3c -l go` writes it into a
# gitignored tree — and neither are the integration machines, so this gate
# writes both before running, exactly as the lane does. That also means the gate judges the generator in the working
# tree rather than an artifact somebody produced earlier.
#
# The BasicHTTP fixtures need the echo server: without it the suite reports 25
# failures that say nothing about the backend, measured on 2026-08-11 while
# this gate was being written.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# Not skip-capable, unlike the clang-dependent gates. `sce_gate_requires_tool`
# exists so a developer missing a heavy toolchain still gets the rest of the
# suite, and it pairs with a lane that installs the package and sets
# SCE_REQUIRE_TOOLS. Neither half fits here: the lane obtains Go through
# `actions/setup-go` rather than a package install, and this gate is only
# selected when the Go backend changed — a skip there is silence about the
# exact change that asked for the check.
command -v go >/dev/null 2>&1 \
    || sce_gate_fail "go is not on PATH, and this gate was selected because the Go backend changed. Install Go (apt install golang, or https://go.dev/dl/) — skipping here would report green on an unverified backend."

CODEGEN="$(sce_gate_codegen)"

sce_gate_http_fixture_server

LOG="$(mktemp -d)"
sce_gate_on_exit "rm -rf '$LOG'"

# Why a `go test -v` log failed, on stderr: each failing case and package, the
# line its assertion wrote (`x_test.go:44: ...`), a panic, and a build error
# (`# pkg` and the `file:line:` under it). The suite's step used to keep only
# the `FAIL` lines, so a red verdict named the case and not what it saw, and
# the case had to be run again to learn it (2026-11-10, a composed-send case).
# One reader for every `go test` of this gate, so no step reports less.
go_failures() {
    grep -m 60 -E '^(--- FAIL|FAIL|panic:|# )|^\s+.*_test\.go:[0-9]+:|^[^ ]+\.(go|scxml):[0-9]+' "$1" >&2 || true
}

# `-v` matches the lane, whose summary step counts the per-case `--- PASS:`
# lines out of this log. It also gives this gate a case count rather than a
# package count to hold a floor against.
#
# SCE_CODEGEN names the generator built above to the engine inbox's history cases
# (backends/go/tests/engine_inbox), which hand the runs they record to its
# `check-inbox-history` (docs/adr/0147, D3).
part_suite() {
    sce_gate_step "running the Go conformance suite"
    status=0
    sce_gate_tested --log "$LOG/go.log" --cwd backends/go/tests \
        -- env SCE_CODEGEN="$CODEGEN" go test ./... -v -count=1 || status=$?

    if (( status != 0 )); then
        go_failures "$LOG/go.log"
        sce_gate_fail "Go conformance suite failed"
    fi

    # A suite that compiles nothing exits 0 with no case lines at all, which reads
    # as a pass in the status alone. The floor is 200 against a current 215.
    cases="$(grep -cE '^--- (PASS|FAIL):' "$LOG/go.log" || true)"
    if (( cases < 200 )); then
        tail -n 20 "$LOG/go.log" >&2
        sce_gate_fail "only $cases Go case(s) ran (expected at least 200) — the suite covered less than its name claims"
    fi

    sce_gate_step "$cases Go case(s) passed"

    # The inbox history cases skip without SCE_CODEGEN, and a skip is no `--- FAIL:`
    # line and no failing status, so each is held to have passed by name: a run that
    # lost the variable would otherwise judge no history and read as green.
    for history_case in TestEveryRunOfTheInboxIsLinearizableToItsPromise \
        TestAnOwnEventIsInvokedBeforeTheDrainItMakes \
        TestARecordedRunWithAnEnqueueLeftOutIsRefused \
        TestARecordedRunWithTwoInputsOfOnePosterEnteredInReverseIsRefused; do
        grep -qE "^--- PASS: $history_case " "$LOG/go.log" \
            || sce_gate_fail "the Go inbox history case $history_case did not pass: it judged no history"
    done
    sce_gate_step "the Go engine inbox's histories were judged by check-inbox-history"
}

# What the generator writes for the Go backend, and the two runs over it.
part_generated() {
    sce_gate_step "generating the Go W3C suite"
    "$CODEGEN" generate-w3c -l go >/dev/null \
        || sce_gate_fail "Go W3C generation"

    # The integration machines are not committed either (docs/adr/0097, the
    # amendment of 2026-12-17): the script `go generate ./integration` runs writes
    # them with the generator built above.
    sce_gate_step "writing the Go integration machines"
    SCE_CODEGEN="$CODEGEN" bash backends/go/tests/integration/generate.sh >/dev/null \
        || sce_gate_fail "writing the Go integration machines (go-integration, go-static-datamodel)"

    sce_gate_parts suite trace_port_runs
}

# The engine's own tests, which no gate and no CI lane ran.
#
# `backends/go/tests` is a module of its own, so `./...` above never reached
# the two modules underneath it: the DOM parser's tests, the JSON payload
# tests, and — the reason this was noticed — the reader that measures this
# backend against `tests/ecmascript/ecma262_semantics.json`. That reader found
# ten of eighty-four ECMA-262 cases answered differently here on the day it was
# written, with the conformance suite above green throughout, so a gate that
# stops at the suite is a gate that reports on the wrong layer.
go_module_tests() {
    local module="$1" module_status=0 module_cases
    sce_gate_step "running the Go $module module's own tests"
    sce_gate_tested --quiet --log "$LOG/go-$module.log" --cwd "backends/go/$module" \
        -- go test ./... -v -count=1 || module_status=$?
    if (( module_status != 0 )); then
        go_failures "$LOG/go-$module.log"
        sce_gate_fail "the Go $module module's tests failed"
    fi
    # Same floor logic as the suite: a package that compiled nothing exits 0
    # with no case lines at all, which reads as a pass in the status alone.
    module_cases="$(grep -cE '^--- (PASS|FAIL):' "$LOG/go-$module.log" || true)"
    if (( module_cases < 1 )); then
        tail -n 20 "$LOG/go-$module.log" >&2
        sce_gate_fail "the Go $module module ran no tests — it compiled without collecting any"
    fi
    sce_gate_step "$module_cases Go $module case(s) passed"
}
part_lua_module() { go_module_tests lua; }
part_runtime_module() { go_module_tests runtime; }

# The trace port (docs/adr/0115, D4 and D8), which is compiled only with the
# build tag `sce_trace_port`, so neither run above reaches it: the runtime's own
# tests of its writer and recorder, the runs of the W3C documents docs/formal
# has a model of, recorded through the port from the machines the suite
# generated above and held to docs/formal/traces/*.go.json, and the replay of
# each scenario of the properties judge's turnstile, held to its recorded run
# beside it (backends/go/tests/run_trace; docs/adr/0115, D15), and the replay
# of the scenario of each sce-static fixture docs/formal has a model of, held
# to its recorded run (docs/adr/0156, D17). Of the runtime, only its
# `TestTrace` cases: the rest ran above. The floors are the runtime's five
# cases and the package's eleven, for the reason the suite has one: a package
# compiled without its tag holds no case and exits 0.
go_trace_port_tests() {
    local module="$1" package="$2" cases_run="$3" floor="$4" traced_status=0 traced_cases
    sce_gate_step "running the Go $module module's trace port tests (-tags sce_trace_port)"
    sce_gate_tested --quiet --log "$LOG/go-trace-$module.log" --cwd "backends/go/$module" \
        -- go test -tags sce_trace_port -run "$cases_run" "$package" -v -count=1 \
        || traced_status=$?
    if (( traced_status != 0 )); then
        go_failures "$LOG/go-trace-$module.log"
        sce_gate_fail "the Go $module module's trace port tests failed"
    fi
    traced_cases="$(grep -cE '^--- (PASS|FAIL):' "$LOG/go-trace-$module.log" || true)"
    if (( traced_cases < floor )); then
        tail -n 20 "$LOG/go-trace-$module.log" >&2
        sce_gate_fail "only $traced_cases Go $module trace port case(s) ran (expected at least $floor)"
    fi
    sce_gate_step "$traced_cases Go $module trace port case(s) passed"
}
part_trace_port_writer() { go_trace_port_tests runtime . '^TestTrace' 5; }
part_trace_port_runs() { go_trace_port_tests tests ./run_trace/ . 11; }

# The same generator, asked for a module of the caller's own.
#
# `--output-dir` used to emit a fragment: the generated tests imported
# `github.com/newmassrael/sce-go-tests/harness` by literal, and neither go.mod
# nor the harness itself was written, so the tree compiled only inside a
# checkout carrying this repository's module path. The Rust half of that claim
# is gated inside `cargo test`
# (`sce-build/tests/conformance_suite_standalone.rs`); the Go half is here,
# because this is where the Go toolchain is known to exist.
#
# One fixture, not 202: the claim is about packaging, and a module with one
# package exercises go.mod, go.sum and the harness import exactly as a full one
# does.
part_emitted_suite() {
    sce_gate_step "building an emitted Go suite under a module name of its own"
    SUITE="$(mktemp -d)"
    sce_gate_on_exit "rm -rf '$SUITE'"

    "$CODEGEN" generate-w3c -l go \
        --output-dir "$SUITE" \
        --suite-package github.com/sce-gate/conformance \
        -t 144 >/dev/null \
        || sce_gate_fail "emitting a standalone Go suite"

    suite_status=0
    ( cd "$SUITE/backends/go/tests" && go test ./... -v -count=1 ) \
        >"$LOG/go-suite.log" 2>&1 || suite_status=$?
    if (( suite_status != 0 )); then
        cat "$LOG/go-suite.log" >&2
        sce_gate_fail "an emitted Go suite must build and pass from its own tree — that is what --output-dir claims"
    fi

    # Same reason as the floor above, and more load-bearing here: this tree holds
    # one case, so "compiled nothing" and "ran everything" differ by a single line.
    suite_cases="$(grep -cE '^--- (PASS|FAIL):' "$LOG/go-suite.log" || true)"
    if (( suite_cases < 1 )); then
        cat "$LOG/go-suite.log" >&2
        sce_gate_fail "the emitted Go suite ran no cases — it compiled without collecting its fixture"
    fi

    # The import the whole exercise is about. Asserted on the source rather than
    # inferred from the build, because a module that happened to be named like this
    # repository's would compile either way.
    if grep -q 'newmassrael/sce-go-tests' "$SUITE/backends/go/tests/generated/test144/test144_test.go"; then
        sce_gate_fail "the emitted Go test still imports this repository's own module"
    fi

    sce_gate_step "the emitted Go suite built and passed $suite_cases case(s)"
}

sce_gate_parts generated lua_module runtime_module trace_port_writer emitted_suite
