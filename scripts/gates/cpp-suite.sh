#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: cpp-suite.yml
#
# Every ctest case in the main build that the C11 arm does not run: the C++
# engine's own unit suites, the mesh transports, and the cross-device
# conformance drivers.
#
# Measured 2026-08-12, and the measurement is why this exists. `scripts/gate
# --all` was run with a logging shim in place of `ctest`, so every invocation
# recorded its working directory and its arguments. Twenty-eight gates passed
# and exactly three ctest runs happened: two from `w3c-c11` (`-N -L c11` then
# `-L c11`) and one from `forge-cpp` against its own scratch tree. Three of
# these binaries were additionally replaced with loggers that exec the real
# one, and none was executed. So of 382 registered cases, 223 ran and 159 —
# 114 of them `mesh_*`, including all 19 zenoh cases, plus twenty-four C++ unit
# suites — were run by nothing at all. Not by a gate, and not by CI either: no
# workflow configured the main tree, and the C++ conformance job built the
# single `w3c_test_cli` target.
#
# `-L c11` and `-LE c11` are exact complements, so the pair of gates covers the
# registered set with no third list to keep current — that partition is
# asserted below and pinned by `sce-build/tests/ctest_lane_partition.rs`. The
# C++ W3C programs, one per test number, and the interactive suite carry the
# label `w3c_cpp` and not `c11`, so they are in this half too: this gate runs
# them with the rest of the tree, and `w3c-cpp` runs that label alone, as the
# conformance lane that publishes their reports.
#
# SHARDED, when `SCE_CTEST_SHARD=k/N` asks for one part: cpp-suite.yml runs the
# suite as N jobs, since its build outgrew one hosted job (job 138540727626, on
# fac3d022cf, was still compiling the default target when it reached its
# 140-minute ceiling). scripts/lib/ctest_shards.py reads the tests from ctest
# and their build closures from ninja, spreads them, and each job builds and
# runs only its part; the lane's last job holds the parts together
# (`ctest_shards.py verify`). Unset, the gate builds the default target and
# runs every case, which is what the build machines and a developer run.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"


# No port need be free: the C11 BasicHTTP cases' fixture listener takes a port
# the kernel assigns and hands it to them through a port file
# (backends/c/tests/CMakeLists.txt), where it used to bind one fixed port and
# report 13 of these cases Not Run when another listener held it.

sce_main_build_dir
BUILD_DIR="$SCE_MAIN_BUILD_DIR"

# The options this suite's cases are registered under, read back from the
# tree's cache. All default OFF and the configure `sce_main_build_dir` writes
# turns them on (scripts/gates/lib.sh); a tree it did not configure, a
# developer's or one kept from before an option joined that configure, may
# have them off and then registers none of the cases they guard, which no
# count below would notice for the dispatcher's one program or the six
# two-host cases (OPTION_GUARDED_TESTS in tools/git-hooks/gate_registry.py).
# The tree is not reconfigured here, as lib.sh does not reconfigure a build
# type either: the command that fixes it is printed.
for option in SCE_ENABLE_MESH SCE_DISPATCHER_GLIB SCE_ENABLE_NETNS_TESTS; do
    value="$(sed -n "s/^$option:[A-Z]*=//p" "$BUILD_DIR/CMakeCache.txt")"
    [[ "$value" == ON ]] \
        || sce_gate_fail "$BUILD_DIR is configured with $option='$value', not ON, so the cases it guards are not registered. Reconfigure with: cmake -B $BUILD_DIR -D$option=ON"
done

# A killed run leaves its log temporary behind forever; the gate that creates
# them is the one that clears them.
sce_prune_ctest_temporaries "$BUILD_DIR"

count_registered() {
    ctest --test-dir "$BUILD_DIR" -N "$@" | grep -cE '^ *Test +#'
}

registered="$(count_registered -LE c11)"
c11="$(count_registered -L c11)"
total="$(count_registered)"

# The partition is the whole argument for selecting by label rather than by
# name. If the two halves ever stop adding up to the whole, a case belongs to
# neither gate and is back where the 159 were.
if (( registered + c11 != total )); then
    sce_gate_fail "the ctest partition is not total: $registered non-c11 + $c11 c11 != $total registered. A case in neither half is run by no gate — which is the state this gate was added to end."
fi

sce_gate_step "registered non-c11 tests: $registered (of $total)"

# Whether this machine could register the mesh half at all.
#
# The floor below asks "did the tree lose cases", and on a machine without the
# transport SDKs it was answering a different question. The mesh transport
# suites are registered only when `find_package` locates vsomeip3, zenohcxx or
# CycloneDDS, and the configure says so in as many words — `vsomeip3 not found
# — skipping mesh_someip_compile_test`. Measured 2026-08-14 on the build
# machine: 49 mesh cases absent for that reason, 129 non-c11 registered, and
# this gate reported FAILED — a verdict about the author's tree for a fact
# about the machine's installed packages. That is the distinction
# `sce_gate_cannot_run` exists for, and the one
# `gate_registry_contract`/`mnemosyne-cli` already paid for once.
#
# The `..._DIR` cache entries are read rather than the packages re-detected:
# they are what the SAME `find_package` calls that gate the tests left behind,
# so this cannot disagree with the configure the way a second detection would.
missing_transports=()
for _pkg in vsomeip3 zenohcxx CycloneDDS; do
    if grep -q "^${_pkg}_DIR:PATH=.*-NOTFOUND$" "$BUILD_DIR/CMakeCache.txt" 2>/dev/null; then
        missing_transports+=("$_pkg")
    fi
done

if (( ${#missing_transports[@]} > 0 )); then
    sce_gate_cannot_run "this machine has no ${missing_transports[*]}, so the mesh transport cases are not registered ($registered non-c11 here against a floor of 140) and the 'engine + mesh' half this gate is named for cannot be assembled. Nothing is claimed about the tree. Install the SDK(s), or run this gate where they are present — the local workstation registers 178."
fi

if (( registered < 140 )); then
    sce_gate_fail "only $registered non-c11 test(s) registered (expected at least 140) — the gate would report on a smaller set than its name claims"
fi

# ONE SHARD OF THE SUITE, when `SCE_CTEST_SHARD=k/N` asks for one. The plan is
# made from the configured tree before anything is built: the tests the same
# selector registers (`--expect` holds the helper to the count above), the
# outputs each one's command, environment and required files name, and the
# compile and link steps under each in ninja's graph. Every job computes the
# whole plan and writes it beside its own part, so the lane can hold the parts
# to one plan and to the whole suite. The whole-tree build fixture's setup is
# left out of the run: this gate builds the closure of what it runs below, and
# that setup would rebuild everything the shard does not run.
SHARD_PLAN=""
SHARD_TESTS=()
SHARD_TARGETS=()
RUN_SELECTION=()
expected="$registered"
if [[ -n "${SCE_CTEST_SHARD:-}" ]]; then
    SHARD_PLAN="$BUILD_DIR/ctest-shard"
    rm -rf "$SHARD_PLAN"
    plan_status=0
    python3 scripts/lib/ctest_shards.py plan --build "$BUILD_DIR" --label-exclude c11 \
        --expect "$registered" --out "$SHARD_PLAN" "$SCE_CTEST_SHARD" || plan_status=$?
    case "$plan_status" in
        0) ;;
        3) sce_gate_cannot_run "scripts/lib/ctest_shards.py could not plan shard $SCE_CTEST_SHARD on this machine (above)" ;;
        *) sce_gate_fail "scripts/lib/ctest_shards.py refused to plan shard $SCE_CTEST_SHARD (above)" ;;
    esac
    while IFS= read -r line; do
        [[ -n "$line" ]] && SHARD_TESTS+=("$line")
    done <"$SHARD_PLAN/tests"
    while IFS= read -r line; do
        [[ -n "$line" ]] && SHARD_TARGETS+=("$line")
    done <"$SHARD_PLAN/targets"
    expected="${#SHARD_TESTS[@]}"
    if (( expected == 0 )); then
        python3 scripts/lib/ctest_shards.py report --out "$SHARD_PLAN" --executed 0 --disabled 0
        sce_gate_step "shard $SCE_CTEST_SHARD holds no test; the other shards run the suite"
        exit 0
    fi
    RUN_SELECTION=(-R "$(<"$SHARD_PLAN/run-regex")")
    fixture_regex="$(<"$SHARD_PLAN/fixture-regex")"
    if [[ -n "$fixture_regex" ]]; then
        RUN_SELECTION+=(--fixture-exclude-setup "$fixture_regex")
    fi
fi

# Where the build's time went, after it ended either way (the steps it
# finished, the slowest of them, and the targets they belong to). Read, never
# judged: a report that cannot be read says so and decides nothing.
report_build_time() {
    python3 scripts/lib/build_time_report.py "$BUILD_DIR" >&2 \
        || sce_gate_step "the build-time report could not be read from $BUILD_DIR/.ninja_log"
}

# The default target, not a named one, when the gate runs whole. These cases
# span the engine, the mesh transports and the fixtures, and a target list here
# would be the same list-shaped defect this gate exists to remove: a case whose
# target nobody added would be registered, skipped by the build, and then
# reported by ctest as a missing executable rather than as an untested one. A
# shard names targets, and none of them by hand: they are what ctest's own
# registration names, so a case added anywhere brings its target with it, and
# one whose program is not named that way fails in its shard, loudly.
if [[ -n "$SHARD_PLAN" ]]; then
    sce_gate_step "building the ${#SHARD_TARGETS[@]} output(s) shard $SCE_CTEST_SHARD runs and what they are built from"
    if (( ${#SHARD_TARGETS[@]} > 0 )); then
        if ! sce_gate_build "$BUILD_DIR" --target "${SHARD_TARGETS[@]}"; then
            report_build_time
            sce_gate_fail "shard $SCE_CTEST_SHARD build"
        fi
        report_build_time
    fi
else
    sce_gate_step "building the main tree"
    if ! sce_gate_build "$BUILD_DIR"; then
        report_build_time
        sce_gate_fail "main tree build"
    fi
    report_build_time
fi

# The debug-info layout is a property of the binaries, not of CMakeLists.txt,
# and this is the only gate that has both a configured tree and the built
# executables in it.
#
# Both settings it checks are invisible to every other kind of check. A
# `-Wl,--gdb-index` that stops reaching the link — moved outside the
# `LLD_LINKER` guard, dropped by a toolchain that ignores it, or configured
# into a cache CI then restores — leaves the whole suite green while every
# executable regrows the 47 MB of pubname tables the flag exists to consume.
# Reading the option out of CMakeLists.txt would only confirm that someone
# wrote it down, which is the difference between a setting being declared and
# a setting being in effect, so the assertion is made against what came out.
#
# Judged on the largest executable rather than all of them: the property is
# per-link, one binary either carries the section or the flag did not reach
# any link, and readelf over 129 binaries would cost more than it tells.
sce_gate_step "debug-info layout of the emitted binaries"
# `… | sort -rn | head -1` is a RACE, not a pipeline: `head` closes the pipe the
# moment it has its line, and whether `sort` has finished writing by then
# decides whether it dies of EPIPE. Under this file's `set -euo pipefail` that
# death is the gate's verdict. Measured 2026-08-26: green on `6937e04f38`, red
# on `12011b5e9d` with the same tree shape and no test failing —
# `sort: fflush failed: 'standard output': Broken pipe`, and
# `LastTestsFailed.log` absent, which is how a gate-script race disguises
# itself as a suite failure.
#
# Taking the first line in the shell removes the reader that closes early, so
# there is no pipe left to break. An empty listing still leaves `biggest`
# empty and the check below still fires.
#
# A shard judges the largest program it built itself: one it did not build is
# whatever an earlier build left, which says nothing about this one's links.
# Only what CMake links counts, which is what lies in the build tree: a shard's
# outputs also name programs another tool links outside it (the generator,
# `target/debug/sce-codegen`, which cargo links), and the flag above was never
# theirs to carry.
if [[ -n "$SHARD_PLAN" ]]; then
    built=()
    build_root="$(cd "$BUILD_DIR" && pwd -P)"
    for target in ${SHARD_TARGETS[@]+"${SHARD_TARGETS[@]}"}; do
        [[ "$target" == /* ]] || target="$BUILD_DIR/$target"
        [[ -f "$target" && -x "$target" ]] || continue
        [[ "$(realpath "$target")" == "$build_root"/* ]] && built+=("$target")
    done
    listing=""
    if (( ${#built[@]} > 0 )); then
        listing="$(find "${built[@]}" -maxdepth 0 -type f -executable -printf '%s\t%p\n' \
            | sort -rn)"
    fi
else
    listing="$(find "$BUILD_DIR/tests" -maxdepth 1 -type f -executable -printf '%s\t%p\n' \
        | sort -rn)"
fi
biggest="${listing%%$'\n'*}"
biggest="${biggest#*$'\t'}"
[[ -n "$biggest" ]] \
    || sce_gate_fail "no test executable found ${SHARD_PLAN:+among the outputs shard $SCE_CTEST_SHARD built}${SHARD_PLAN:-under $BUILD_DIR/tests} to judge"
sections="$(readelf -S --wide "$biggest")"
grep -q '\.gdb_index' <<<"$sections" \
    || sce_gate_fail "$biggest carries no .gdb_index — -Wl,--gdb-index did not reach the link. Reconfigure with a build type of Debug or RelWithDebInfo and lld available; without it every binary regrows ~47 MB of pubname tables."
if grep -qE '\.debug_gnu_pub(names|types)' <<<"$sections"; then
    sce_gate_fail "$biggest still carries pubname tables alongside .gdb_index — the linker emitted the index without consuming them, so the binary pays for both indexes."
fi
grep -q '\.debug_line' <<<"$sections" \
    || sce_gate_fail "$biggest carries no .debug_line — the tree was built without debug info at all, which is not what this lane is for."

LOG="$(mktemp -d)"
sce_gate_on_exit "rm -rf '$LOG'"

# `--no-tests=error` covers the zero case even if the floor above is ever
# loosened; the count comparison below covers a partial run. A shard adds its
# selection (`-R` naming its tests, and the whole-tree build fixture's setup
# left out), within the same label.
ctest_status=0
sce_gate_tested --log "$LOG/ctest.log" -- ctest --test-dir "$BUILD_DIR" -LE c11 ${RUN_SELECTION[@]+"${RUN_SELECTION[@]}"} \
      --output-on-failure --no-tests=error -j "$(sce_build_jobs)" || ctest_status=$?
(( ctest_status == 0 )) || sce_gate_fail "C++ ctest suite failed"

executed="$(grep -oE 'out of [0-9]+' "$LOG/ctest.log" | tail -1 | grep -oE '[0-9]+')"

# A DISABLED test is registered and deliberately not run — `ctest -N` counts it,
# the run's "out of N" does not. Comparing those two numbers directly therefore
# fails on a tree that merely has a disabled case, which is what the long-form
# `benchmark_*_full` cases are: registered so they can be asked for by name,
# disabled so a routine run does not spend minutes on them.
#
# Measured 2026-08-14: 178 registered, 171 run, 7 disabled, every one of the
# 171 green — reported as a failure. The check's intent is that nothing goes
# missing SILENTLY, so the partition, not the equality, is what to assert: run
# + disabled must account for every registered case, and the disabled ones are
# named rather than merely subtracted.
disabled_names="$(sed -n '/The following tests did not run:/,$p' "$LOG/ctest.log" \
    | grep -E '\(Disabled\)' || true)"
disabled="$(printf '%s' "$disabled_names" | grep -c . || true)"
if (( executed + disabled != expected )); then
    sce_gate_fail "ran ${executed:-0} and skipped $disabled disabled of $expected registered non-c11 test(s)${SHARD_PLAN:+ of shard $SCE_CTEST_SHARD} — $((expected - executed - disabled)) neither ran nor declared themselves disabled"
fi

if (( disabled > 0 )); then
    sce_gate_step "$disabled disabled test(s) not run:"
    printf '      %s\n' $disabled_names >&2
fi

# A SKIPPED test is one that exited its SKIP_RETURN_CODE: it was started and
# said this machine cannot run it. ctest counts it among the passes ("out of
# N" holds it, and the run exits 0), so the partition above cannot see one.
# The two-host mesh cases are the ones that can: their harness makes a user
# namespace for each run (tests/mesh/run_two_host_fixture.sh) and exits 77
# where the machine refuses one, with the reason in the case's output (ctest
# keeps every case's output in Testing/Temporary/LastTest.log). A
# suite with such a case did not run what this gate claims, and says so: 3,
# could not run, naming the cases, whatever the others did.
skipped_names="$(sed -n '/The following tests did not run:/,$p' "$LOG/ctest.log" \
    | grep -E '\(Skipped\)' || true)"
if [[ -n "$skipped_names" ]]; then
    sce_gate_step "the cases this machine could not run ($BUILD_DIR/Testing/Temporary/LastTest.log holds each one's reason):"
    printf '%s\n' "$skipped_names" >&2
    sce_gate_cannot_run "ctest skipped $(printf '%s\n' "$skipped_names" | grep -c .) case(s): they exited their SKIP_RETURN_CODE, saying this machine cannot run them, so the suite${SHARD_PLAN:+ shard $SCE_CTEST_SHARD} is not judged here. The two-host mesh cases need a user namespace; 'bash tests/mesh/run_two_host_fixture.sh --probe' says why this machine refuses one."
fi
sce_gate_step "$executed C++ test(s) passed${SHARD_PLAN:+ in shard $SCE_CTEST_SHARD}"

# What this shard ran, for the lane's last job to hold beside the other
# shards' (`ctest_shards.py verify`).
if [[ -n "$SHARD_PLAN" ]]; then
    python3 scripts/lib/ctest_shards.py report --out "$SHARD_PLAN" \
        --executed "$executed" --disabled "$disabled"
fi
