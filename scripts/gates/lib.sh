#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Shared helpers for the gate scripts under `scripts/gates/`.
#
# Every gate is a standalone script: `scripts/gate <slug>` runs one, and so
# does executing the file directly. That is the property the previous
# arrangement lacked — the gates lived inline in the pre-push hook, so the
# only way to exercise one was to attempt a push, and the "run this before
# pushing" recipes ended up written down in prose elsewhere instead of being
# runnable.
#
# Sourcing this file puts the caller at the repository root, so a gate body
# can use repo-relative paths without restating the `cd`.
#
# The bash this library is written for is 3.2, the one a hosted macOS runner
# carries as /bin/bash: a gate whose target only a macOS host builds
# (`tls-targets`, with Xcode and the Android NDK) runs its script on that
# runner, where a workflow installs no package (docs/adr/0145), so no newer bash
# is there to run it. Neither this file nor a library it sources uses what bash
# 4 added (an associative array, `mapfile`, a case modification, a nameref),
# and an array that may be empty is expanded as `${a[@]+"${a[@]}"}`, since a
# bash before 4.4 reads an empty array as unset under `set -u`. A gate script
# that only a Linux host runs may use any of it. The self-test of
# tools/git-hooks/gate_registry.py holds this file, what it sources and every
# gate a macOS host runs to that (`a-gate-a-macos-host-runs-reads-as-bash-3.2`).

set -euo pipefail

SCE_REPO_ROOT="$(git rev-parse --show-toplevel)"
cd "$SCE_REPO_ROOT"

# Name of the running gate, used in failure messages. Derived from the
# script filename so a gate cannot report a slug it is not.
SCE_GATE_SLUG="$(basename "${BASH_SOURCE[1]:-unknown}" .sh)"
# The script itself, as a command run from the repository root.
_SCE_GATE_SCRIPT="${BASH_SOURCE[1]:-unknown}"
_SCE_GATE_SCRIPT="${_SCE_GATE_SCRIPT#"$SCE_REPO_ROOT"/}"
# Where the gate leaves the reason of a skip for the runner that started it
# (`scripts/gate`, which counts the gate apart from a pass by it). Taken out of
# the environment, so nothing the gate starts writes there unasked: the tests
# of this library that a gate runs skip on purpose, and are no skip of that
# gate. A gate that runs a script of its own that may skip hands it on by name.
SCE_GATE_SKIP_NOTE_FILE="${SCE_GATE_SKIP_NOTE:-}"
unset SCE_GATE_SKIP_NOTE

# Whether a run of several test programs goes on after one that failed, and a
# gate of several parts after one that is red ("A gate of several judgements
# says every one that is red", below). `cargo test` runs the programs it selects
# one after another, ends at the first that fails and says nothing of those
# after it, and Gradle does so with test tasks. A developer and a landing want
# that: the first failure, and the machine back. A hosted lane sets
# SCE_GATE_NO_FAIL_FAST=1, since nobody iterates on a runner and what a run left
# unjudged waits for the next push. It is a choice of what is reported and no
# other verification.
#
# A `cargo test` that selects more than one test program takes the switch by
# the word `${SCE_GATE_NO_FAIL_FAST:+--no-fail-fast}`, and a Gradle run of more
# than one test task by `${SCE_GATE_NO_FAIL_FAST:+--continue}`, in a gate and in
# a script a gate runs alike; `sce_gate_part` takes it for a gate's parts.
# `gate_registry_contract` refuses such a `cargo test` without it, and a hosted
# step that runs a gate which takes the switch and leaves it unset. A value that
# says no is taken out of the environment here, so that these words read it as
# no.
case "${SCE_GATE_NO_FAIL_FAST:-}" in
    "" | 0 | false) unset SCE_GATE_NO_FAIL_FAST ;;
esac

# The mesh transport SDKs a build machine carries, put where CMake and the
# loader look. `tests/CMakeLists.txt` registers the transport suites only where
# `find_package` finds vsomeip3, zenohcxx and CycloneDDS, and `cpp-suite`
# refuses (exit 3) a tree that registered fewer. bx installs the three under a
# prefix of their own, as the `[platform.linux.tools.mesh-transports]` tool of
# bx.toml, at the path `scripts/install_mesh_transports.sh` derives from its
# revision; the hosted lane exports its own prefix the same way. Done for every
# gate, because the gates that configure the main tree share `build/`, and a
# tree configured once with the SDKs and once without would flip what it
# registers. Where the prefix is absent nothing changes.
_sce_mesh_rev="$(sed -n 's/^MESH_TRANSPORTS_REV="\([0-9][0-9]*\)"$/\1/p' "$SCE_REPO_ROOT/scripts/install_mesh_transports.sh" 2>/dev/null || true)"
if [ -n "$_sce_mesh_rev" ] && [ -d "$HOME/.local/share/sce-mesh-transports/$_sce_mesh_rev/lib" ]; then
    _sce_mesh_prefix="$HOME/.local/share/sce-mesh-transports/$_sce_mesh_rev"
    export CMAKE_PREFIX_PATH="$_sce_mesh_prefix${CMAKE_PREFIX_PATH:+:$CMAKE_PREFIX_PATH}"
    export LD_LIBRARY_PATH="$_sce_mesh_prefix/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    unset _sce_mesh_prefix
fi
unset _sce_mesh_rev

# Cargo's home kept out of what every Rust build of a gate writes, so that a
# gate's outputs are the same bytes in every account and checkout:
# scripts/lib/reproducible_paths.sh says how and why there. Done for every
# gate, because the gates share `target/`, and a crate built once with the
# mapping and once without would be rebuilt by each.
source "$SCE_REPO_ROOT/scripts/lib/reproducible_paths.sh"

# Every rustc warning an error in every Rust build of a gate, and so of every
# hosted lane and bx unit: the policy is the checks', not the crates', which
# deny none themselves (scripts/lib/rust_warnings.sh says why).
source "$SCE_REPO_ROOT/scripts/lib/rust_warnings.sh"

# The tag that marks a directory as a cache (`sce_gate_build_cache` below).
source "$SCE_REPO_ROOT/scripts/lib/cachedir_tag.sh"

# Fail the gate with a message that names the slug. The slug — not a stage
# number — is the stable identifier: it survives reordering, so a failure
# message, a doc reference and a memory note all keep pointing at the same
# gate after the run order changes.
sce_gate_fail() {
    sce_gate_error "$1"
    exit 1
}

# The same message without ending the gate, for a finding that must still let
# the gate print the verdicts after it; the caller decides the exit.
sce_gate_error() {
    printf '\nERROR gate[%s]: %s\n' "$SCE_GATE_SLUG" "$1" >&2
}

# Exit status for "this check could not run", kept distinct from 1 ("what the
# gate judges is wrong"). The two are different verdicts about different
# parties: exit 1 says the author's tree is bad, exit 3 says the gate judged
# nothing: a tool or an input of its own is missing, or a tool it ran ended
# before it answered. The message says which.
#
# Collapsing them is not a cosmetic loss. `gate_registry_contract` drives
# `ledger-citations.sh` over a fixture holding a real citation and asserts the
# gate accepts it; on a machine without the rev-pinned `mnemosyne-cli` the gate
# refused — correctly, and saying so — and the assertion reported "the staged
# gate rejected a real citation". A verdict about the author's text for a fault
# in the checker's own inputs. Measured on the build machine 2026-08-12: two
# tests red, nothing wrong with the tree.
#
# `tools/mnemosyne-adoption/migrate_citations.py` reached the same conclusion
# first and named the constant `EXIT_CANNOT_RUN`; the value is 3 here so the
# two halves of one gate agree.
sce_gate_cannot_run() {
    local why="${1%%$'\n'*}"
    printf '\nERROR gate[%s]: cannot run — %s\n' "$SCE_GATE_SLUG" "$1" >&2
    # And where a hosted run is read without its logs, for its job is as red as one
    # that judged. From 2026-12-28 to 30 two lanes of main judged nothing at all, and
    # their reds were taken for verdicts.
    if [[ "${GITHUB_ACTIONS:-}" == true ]]; then
        printf '::error title=%s judged nothing::%s\n' "$SCE_GATE_SLUG" "${why//%/%25}" >&2
    fi
    exit 3
}

# End the gate as "could not run" where a formal judge judged nothing, saying
# why: `sce_gate_judge_ran <status> <what a missing tool asks for>`, after
# every `sce-codegen formal` judge that runs a tool, with the status the judge
# left with. `SCE_ERROR_CONTRACT.md` §6 gives each way to judge nothing a
# status of its own, and this is the one place a gate reads them, so none
# reports a run that lacked memory as a tool to install: until 2026-12-18 the
# three shared a status and each gate had its own arm for it, and two lanes
# whose runs of Apalache ran out of memory told their reader to install it. It
# returns for any other status, which is the gate's to judge.
sce_gate_judge_ran() {
    case "$1" in
        15) sce_gate_cannot_run "$2" ;;
        16) sce_gate_cannot_run "a tool ran out of the memory the judge gave it, named above. The tool is there and no install changes this: the run needs more memory (--memory, or a machine with more), or a model that asks less" ;;
        17) sce_gate_cannot_run "a clock ended a tool before it decided, named above. The tool is there and no install changes this: the run needs more time (--guard), or a bound of work it decides within" ;;
    esac
}

# ── A landing counts no skip as a pass ─────────────────────────────
#
# main moves only through the bx landing queue, which judges a candidate by the
# gates its push selects and lands it only when every one exits 0. A gate that skips
# and exits 0 for want of a tool would be counted there as a pass that measured
# nothing. So the runner exports SCE_GATE_LANDING for a landing's run
# (`scripts/gate --landing`, which every unit of a landing's plan carries), and
# every skip site in this file asks `sce_gate_landing` first and ends with 3,
# could not run, which bx reports as not measured: the integrator judges the
# item again and then sends it back, and never lands it. Outside a landing a
# skip stays a skip, so a developer without the tool can still push.

# True when this run is a landing's.
sce_gate_landing() {
    case "${SCE_GATE_LANDING:-}" in
        "" | 0 | false) return 1 ;;
        *) return 0 ;;
    esac
}

# ── A gate that ends early says which of two ends it is ────────────
#
# A gate script ends 0 before its last line for one of two causes, and a reader
# of the status alone cannot tell them apart:
#
#   sce_gate_skip    a cause OUTSIDE THE TREE (a tool, a host, a variable) kept
#                    the gate from the rest of what it was asked to judge. It is
#                    no verdict: 3 in a landing, and 0 with the reason said
#                    anywhere else, which the runner counts apart from a pass;
#   sce_gate_judged  an answer ABOUT THE TREE: what this run was asked for is
#                    judged, or the tree holds none of it (a shard with no test,
#                    a commit with nothing staged, a HEAD with no release tag).
#
# There is no third way to end early, and one way to reach the end without
# having judged all: a suite that passed and whose tests gave checks up, which
# `sce_gate_tested` counts and treats as a skip of what they are. In a part of a
# gate each of the two ends that part ("A gate of several judgements says every
# one that is red", below).
#
# A bare `exit 0` says neither, which is how
# `generated-deterministic` said "skipped" and passed in every landing until
# 2026-12-24, past the rule above. `a-gate-ends-early-in-one-of-two-ways` in the
# self-test of tools/git-hooks/gate_registry.py refuses one in a gate script,
# and a `sce_gate_judged` whose condition is a tool, a host or an unset variable.

# Skip the rest of the gate for the reason given: exit 0 with the reason said,
# or, in a landing, exit 3. The one way a gate skips a check it was asked for.
sce_gate_skip() {
    _sce_gate_note_skip "$1"
    exit 0
}

# Say that this run skipped something for the reason given, and leave the reason
# for the runner; in a landing, end the gate with 3.
_sce_gate_note_skip() {
    sce_gate_landing \
        && sce_gate_cannot_run "$1 This run is a landing's, where a skip is not a pass."
    printf 'SKIP gate[%s]: %s\n' "$SCE_GATE_SLUG" "$1" >&2
    if [[ -n "$SCE_GATE_SKIP_NOTE_FILE" ]]; then
        printf '%s\n' "$1" >>"$SCE_GATE_SKIP_NOTE_FILE"
    fi
}

# The checks the tests of a suite that passed gave up, counted from its log `$1`
# and skipped as the gate's own are: a test that finds its tool missing returns,
# and its harness calls that a pass. Each says so in a line
# `SKIP <n> <test>: <reason>` (`say` in sce-build/crates/toolchain/src/skip.rs),
# which may stand behind the name of the test. `$2` is 1 where the suite's output was not shown,
# and the lines then are.
_sce_gate_count_given_up() {
    local log="$1" quiet="$2" count line='SKIP [0-9]+ [^ ]+: .*'
    count="$(grep -cE "$line" "$log" || true)"
    [[ "${count:-0}" != 0 ]] || return 0
    if [[ "$quiet" == 1 ]]; then
        grep -oE "$line" "$log" >&2 || true
    fi
    _sce_gate_note_skip "$count check(s) were given up by tests that passed, each in a line \`SKIP <n> <test>: <reason>\` above."
}

# End the gate with what this run was asked to judge judged, or none of it in
# the tree, saying which: `sce_gate_judged <what was judged, or is not there>`.
# Past a part that did not pass that is not so, and is not said.
sce_gate_judged() {
    if sce_gate_parts_passed; then
        sce_gate_step "$1"
    fi
    exit 0
}

# Skip the gate where this run was given nothing for it to judge: a gate whose
# entry names what that is (`nothing_to_judge_without`, "What a gate has nothing
# to judge without" in tools/git-hooks/gate_table.py) calls this before anything
# else, and the entry's words are the reason. A plan and a run that selects leave
# such a gate out and name it, so only a run that named the gate comes here.
sce_gate_requires_subject() {
    local why
    why="$(python3 -I "$SCE_REPO_ROOT/tools/git-hooks/gate_table.py" nothing-to-judge "$SCE_GATE_SLUG")" \
        || sce_gate_cannot_run "the gate table could not say whether this run gives it anything to judge (above)"
    [[ -z "$why" ]] || sce_gate_skip "nothing to judge: $why."
}

# Run a test suite whose cases skip on a missing tool unless SCE_REQUIRE_TOOLS
# is set (`sce_build::toolchain::skipped`, the one way a test gives a check up),
# and fail the gate if it fails: `sce_gate_run_suite <label> <command...>`.
#
# In a landing the suite runs under SCE_REQUIRE_TOOLS, so a case that would
# skip fails instead, with a message that names the variable. A failure whose
# output names it is a tool this machine lacks, so the gate ends 3, could not
# run, rather than 1, which would blame the tree for the machine; any other
# failure is the tree's. Anywhere else such a case passes, and
# `sce_gate_tested` counts it and tells the runner. The output is shown in full
# as it runs and kept only to be read here.
#
# A pipe, whose status is read off the suite's side of it, and not a process
# substitution with a `wait` for the writer behind it: a `wait` that names no
# process waits for every child of the shell, and a gate that runs a suite has
# one that does not end with it. Measured 2026-11-22: `workspace-tests` starts
# the W3C HTTP fixture server as a child and stops it when the script exits, so
# on three machines the unit sat in that `wait` after its suites had passed,
# until the fleet's idle limit ended it (item 357, ten hours of the landing
# queue).
#
# The suite runs through `sce_gate_tested`, so a failure ends the gate with
# the command that reruns the one test that failed ("The smallest rerun of
# what failed", below).
sce_gate_run_suite() {
    local label="$1" log status=0
    shift
    log="$(mktemp)"
    sce_gate_on_exit "rm -f '$log'"
    if sce_gate_landing; then
        sce_gate_tested --log "$log" -- env SCE_REQUIRE_TOOLS=1 "$@" || status=$?
    else
        sce_gate_tested --log "$log" -- "$@" || status=$?
    fi
    (( status == 0 )) && return 0
    if sce_gate_landing && grep -q "SCE_REQUIRE_TOOLS" "$log"; then
        sce_gate_cannot_run "$label: a case found a tool or a built program missing on this machine (its message names SCE_REQUIRE_TOOLS, above). This run is a landing's, where a skip is not a pass."
    fi
    sce_gate_fail "$label"
}

# ── The smallest rerun of what failed ──────────────────────────────
#
# A red gate ends with the commands that reproduce exactly what failed, under
# one heading (`scripts/gate`, "What a red gate ends with"): the one test, the
# one ctest case, the one output ninja could not make, the one mutation case.
# A gate used to end with "run just this one with: scripts/gate <slug>", which
# builds and runs the whole gate, or a whole shard of it, to see one test fail
# again. Each runner names what failed in a report of its own, and
# scripts/lib/repro.py reads that report and writes the commands; this is where
# a gate hands it the report.
#
#   sce_gate_tested [--quiet] [--cwd <dir>] [--log <file>] [--first <command>]...
#           [--report <dir>]... -- <command...>
#       runs the command as a gate runs a suite, its output shown as it comes
#       (not with --quiet, for a gate that shows only what it reads out of it;
#       of a red ctest run each failed test is then shown,
#       `_sce_gate_show_failed_ctests`) and kept (in <file>, when the gate
#       reads it afterwards), with the runner asked for the machine-readable
#       report the reader takes (`repro.py prepare`: ctest's JUnit, go's
#       -json, pytest's JUnit, swift's xUnit). When it fails the commands are
#       recorded; its status is the command's. When it passes, the checks its
#       tests gave up are counted and are a skip of the gate
#       (`_sce_gate_count_given_up`). `--first` is what a clean checkout runs
#       before it, and `--report` a directory a Gradle test task writes its
#       results to.
#   sce_gate_repro_from <log> [--cwd <dir>] [--first <command>]...
#           [--report <dir>]... [--changed <path>]... -- <command...>
#       records from output the gate kept itself.
#
# The commands go to the file `scripts/gate` hands each gate
# (SCE_GATE_REPRO_FILE), which it prints when the gate fails. A gate script run
# by itself has no runner around it, so this library keeps a file of its own
# and prints it when the script ends red. Recording never decides a verdict:
# what goes wrong in it is said and the gate goes on.
#
# A CMake tree the gate configured is registered with how it was configured
# (`sce_gate_configure_tree` and its siblings), so a command that builds in it
# starts from a clean checkout with that configure.
SCE_GATE_REPRO_PY="$SCE_REPO_ROOT/scripts/lib/repro.py"
_SCE_GATE_REPRO_OWN=0
if [[ -z "${SCE_GATE_REPRO_FILE:-}" ]]; then
    SCE_GATE_REPRO_FILE="$(mktemp)"
    _SCE_GATE_REPRO_OWN=1
fi
export SCE_GATE_REPRO_FILE
# The trees, as two arrays of one index, a tree's directory in the first and the
# command that configured it in the second, in the order they were registered:
# a map of directory to command is an associative array, which bash 3.2 lacks.
SCE_GATE_TREE_DIRS=()
SCE_GATE_TREE_CONFIGURES=()

# Register CMake tree `$1` as configured by the command `$2...`. A tree
# configured again keeps its index and takes the later command.
_sce_gate_tree_register() {
    local dir="$1" at=0
    shift
    while (( at < ${#SCE_GATE_TREE_DIRS[@]} )); do
        [[ "${SCE_GATE_TREE_DIRS[at]}" == "$dir" ]] && break
        at=$(( at + 1 ))
    done
    SCE_GATE_TREE_DIRS[at]="$dir"
    SCE_GATE_TREE_CONFIGURES[at]="$(printf '%q ' "$@")"
}

# What every record is handed besides the command: the trees and, while the
# W3C HTTP fixture server is up, the path it serves.
_sce_gate_repro_common() {
    local at=0
    _SCE_GATE_REPRO_ARGS=()
    while (( at < ${#SCE_GATE_TREE_DIRS[@]} )); do
        _SCE_GATE_REPRO_ARGS+=(--tree "${SCE_GATE_TREE_DIRS[at]}" "${SCE_GATE_TREE_CONFIGURES[at]}")
        at=$(( at + 1 ))
    done
    if [[ -n "${SCE_GATE_HTTP_FIXTURE_PID:-}" ]]; then
        _SCE_GATE_REPRO_ARGS+=(--http-fixture "${SCE_GATE_HTTP_FIXTURE_PATH:-/}")
    fi
}

sce_gate_repro_from() {
    local log="$1"
    shift
    local -a opts=()
    while (( $# )); do
        case "$1" in
            --cwd | --first | --changed | --report | --dir | --since)
                opts+=("$1" "$2")
                shift 2
                ;;
            --)
                shift
                break
                ;;
            *)
                sce_gate_error "sce_gate_repro_from: unknown option $1; nothing recorded"
                return 0
                ;;
        esac
    done
    [[ -f "$SCE_GATE_REPRO_PY" ]] || return 0
    _sce_gate_repro_common
    python3 -I "$SCE_GATE_REPRO_PY" record --out "$SCE_GATE_REPRO_FILE" --log "$log" \
        ${opts[@]+"${opts[@]}"} ${_SCE_GATE_REPRO_ARGS[@]+"${_SCE_GATE_REPRO_ARGS[@]}"} -- "$@" \
        || sce_gate_step "scripts/lib/repro.py could not record the command that reproduces this failure (above)"
    return 0
}

# The command, in its directory, its stderr with its stdout; and what of it is
# shown, all of it kept in the log.
_sce_gate_tested_run() {
    local cwd="$1"
    shift
    ( if [[ -n "$cwd" ]]; then cd "$cwd" || exit 1; fi; "$@" ) 2>&1
}
_sce_gate_tested_show() {
    if [[ "$2" == 1 ]]; then
        cat >"$1"
    else
        tee "$1"
    fi
}

# What a red ctest run that was not shown says of its failures, from its log
# `$1`: for each test that did not pass, ctest's line on it, which says how it
# ended (`***Failed`, a status other than 0; `***Exception`, the signal;
# `***Timeout`, the clock), and all the test printed (--output-on-failure), a
# report of ThreadSanitizer among it; then ctest's summary. Nothing of the log
# of another runner. A gate that ran its W3C programs so named w3c_cpp_579 as
# failed on 2026-12-26 and showed neither, and its log went with the machine.
_sce_gate_show_failed_ctests() {
    awk '
        function ended() {
            if (failed && !printed) print "    (this test printed nothing)"
            failed = 0
        }
        /^ *[0-9]+\/[0-9]+ Test +#[0-9]+: / {
            ended()
            failed = /\*\*\*/ && !/\*\*\*Skipped/ && !/\(Disabled\)/
            printed = 0
            if (failed) print
            next
        }
        /^ +Start +[0-9]+: / { ended(); next }
        /^[0-9]+% tests passed, / { ended(); summary = 1 }
        failed && /[^ \t\r]/ { printed = 1 }
        failed || summary
    ' "$1" >&2
}

sce_gate_tested() {
    local cwd="" log="" dir render="-" since status=0 quiet=0 word
    local -a opts=() prepared=() run=()
    while (( $# )); do
        case "$1" in
            --quiet)
                quiet=1
                shift
                ;;
            --cwd)
                cwd="$2"
                opts+=(--cwd "$2")
                shift 2
                ;;
            --log)
                log="$2"
                shift 2
                ;;
            --first | --report)
                opts+=("$1" "$2")
                shift 2
                ;;
            --)
                shift
                break
                ;;
            *) sce_gate_fail "sce_gate_tested: unknown option $1" ;;
        esac
    done
    (( $# )) || sce_gate_fail "sce_gate_tested: no command to run"
    dir="$(mktemp -d)"
    sce_gate_on_exit "rm -rf '$dir'"
    [[ -n "$log" ]] || log="$dir/output.log"
    run=("$@")
    # The command its runner reports in a form the reader takes. Should the
    # reader be missing or refuse, the command runs as given: a report is
    # worth asking for, never worth not running the suite. The reader ends
    # every word with a NUL, read one at a time (`mapfile -d ''` is bash 4.4).
    if [[ -f "$SCE_GATE_REPRO_PY" ]]; then
        while IFS= read -r -d '' word; do
            prepared+=("$word")
        done < <(python3 -I "$SCE_GATE_REPRO_PY" prepare --dir "$dir" -- "$@")
    fi
    if (( ${#prepared[@]} > 1 )); then
        render="${prepared[0]}"
        run=("${prepared[@]:1}")
    fi
    since="$(date +%s)"
    # The group is on the left of `||`, so `set -e` does not end the gate
    # when the pipeline fails; the command's own status is read from
    # PIPESTATUS. "go" is `go test -json`, whose events are kept for the
    # reader and given back to the log as the text `-v` prints.
    {
        if [[ "$render" == go ]]; then
            _sce_gate_tested_run "$cwd" "${run[@]}" \
                | tee "$dir/go.json" | python3 -I "$SCE_GATE_REPRO_PY" render-go | _sce_gate_tested_show "$log" "$quiet"
            status="${PIPESTATUS[0]}"
        else
            _sce_gate_tested_run "$cwd" "${run[@]}" | _sce_gate_tested_show "$log" "$quiet"
            status="${PIPESTATUS[0]}"
        fi
    } || true
    if (( status != 0 )); then
        if [[ "$quiet" == 1 ]]; then
            _sce_gate_show_failed_ctests "$log"
        fi
        sce_gate_repro_from "$log" --dir "$dir" --since "$since" ${opts[@]+"${opts[@]}"} -- "$@"
    else
        _sce_gate_count_given_up "$log" "$quiet"
    fi
    return "$status"
}

# How many parallel jobs a build inside a gate may ask this machine for.
#
# The rule and the measurement that produced it live in
# `scripts/lib/sce_build_jobs.sh`, which is where they had to move once the
# readers stopped being only gates: `smoke_embed_consumer.sh` and
# `check_clang_format.sh` are reached by a gate and by the pre-commit hook but
# are standalone scripts, and sourcing THIS file would `cd` them to the
# repository root and make them report as a gate.
#
# ⚠ THAT RULE IS A SECOND SPELLING of the one the build wrapper uses when it
# sizes a remote run (cores minus the current run queue, never below one). The
# gates cannot simply call that wrapper: several of them link against artifacts
# an earlier gate left at a local path, so they cannot leave this machine at
# all.
#
# ⚠ Sourced HERE, inside the function, not at file scope: `gate_registry_contract`
# materialises a SUBSET of the tree into a temp dir and runs the gates there, so
# a top-level source of a file that subset does not carry kills every gate
# before it starts. `sce_gate_codegen` and `sce_gate_http_fixture_server` source
# their own libraries the same way, and those siblings are the contract.
sce_build_jobs() {
    source "$SCE_REPO_ROOT/scripts/lib/sce_build_jobs.sh"
    sce_build_jobs_value
}

# Progress line within a gate that runs several commands.
sce_gate_step() {
    printf '  [%s] %s\n' "$SCE_GATE_SLUG" "$1" >&2
}

# Build a configured tree, and when the build fails, SAY WHY.
#
# NOT `cmake --build … >/dev/null`, which is what five gates asked for and
# which is a diagnosis-proof redirection: ninja prints the compiler's own
# output on STDOUT, so a build that dies leaves the gate log holding nothing
# but the gate's five-word failure line. MEASURED 2026-08-19 on the build
# machine: a GCC internal compiler error inside a mesh test translation unit
# took three separate probes to name, because `cpp-suite` reported "main tree
# build" and the error itself had gone to /dev/null. The failure was real, the
# gate was right to stop, and the log could not say what had happened.
#
# Quiet on success for the reason the redirection was there in the first place
# — a passing gate's log is read by someone looking for the ONE failure in it,
# and a full compile log buries that. The output is captured either way and the
# tail is emitted only when the build fails, which is the shape `scripts/mutate`
# already uses (a quiet build plus a verbose replay) and the shape this file's
# ctest callers use (`tee` + `PIPESTATUS[0]`).
#
# WHERE THE TIME GOES is said while the build runs, because a build that runs
# into its job's ceiling never reaches a line after it. From 2026-11-21 every
# run of the C++ suite's lane was cancelled at its ceiling with nothing in the
# log between "building the main tree" and the cancel (job 138540727626, 15:24
# to 17:26), so two hours could not be attributed to anything. Ninja numbers
# each step it starts (`NINJA_STATUS`: steps finished, steps in the build,
# seconds since it started); the first of those lines, which carries the
# build's size, and then one a minute (`SCE_GATE_BUILD_PROGRESS_S`) go to
# stderr. The whole output stays in `<build-dir>/sce_gate_build.<gate>.log`,
# where a lane can upload it whatever the build's end, and `.ninja_log` beside
# it holds every step the build finished (scripts/lib/build_time_report.py
# reads it).
#
# WHAT IT HELD IN MEMORY is said when it ends, with the jobs it was asked for
# and what the machine has (`_sce_gate_build_progress`): the job count is the
# processors alone (scripts/lib/sce_build_jobs.sh), and whether that many
# compiles fit beside one another is otherwise found out by the kill of one.
#
# Usage: sce_gate_build <build-dir> [extra cmake --build args...]
#        || sce_gate_fail "<what was being built>"
# `--parallel` is supplied here so the job-count rule stays in one place.
sce_gate_build() {
    local dir="$1"
    shift
    local log="$dir/sce_gate_build.${SCE_GATE_SLUG:-gate}.log"
    local statuses=() jobs
    jobs="$(sce_build_jobs)"
    # A tree that does not exist cannot hold its log, and its build fails;
    # the output is kept for the failure report all the same.
    if [[ ! -d "$dir" ]]; then
        log="$(mktemp)"
        sce_gate_on_exit "rm -f '$log'"
    fi

    # The group is on the left of `||`, so `set -e` does not end the gate
    # when the pipeline fails; the build's own status is read from PIPESTATUS.
    # The runner is told which log the build writes while it runs, and that it
    # has ended once it has (`_sce_gate_build_note`).
    _sce_gate_build_note "$log"
    {
        NINJA_STATUS="${NINJA_STATUS:-[%f/%t %es] }" \
            cmake --build "$dir" "$@" --parallel "$jobs" 2>&1 \
            | tee "$log" | _sce_gate_build_progress "$jobs" "$(_sce_gate_own_cgroup)"
        statuses=("${PIPESTATUS[@]}")
    } || true
    _sce_gate_build_note ""
    if [[ "${statuses[0]:-1}" == 0 ]]; then
        return 0
    fi
    sce_gate_repro_from "$log" -- cmake --build "$dir" "$@"

    # stderr, not stdout: the caller's `sce_gate_fail` writes there too, so the
    # cause and the verdict land in the same stream in the order they happened.
    #
    # From ninja's own `FAILED:` marker rather than from the end of the log.
    # A tail is the obvious choice and it was the wrong one: this tree's build
    # emits a JSON manifest line per generated file, and ninja keeps running its
    # other edges after one fails, so the last sixty lines were sixty manifests
    # and the compiler's message sat above the window. Measured 2026-08-19, the
    # first use of this helper in anger — a `sce-codegen` crash whose one line
    # of evidence ("Illegal instruction") had to be grepped out by hand.
    local first_failed
    first_failed="$(sed -n '/^FAILED:/{=;q;}' "$log")"
    if [[ -n "$first_failed" ]]; then
        printf '  [%s] build failed; from the first FAILED edge:\n' "$SCE_GATE_SLUG" >&2
        sed -n "${first_failed},$((first_failed + 79))p" "$log" >&2
    else
        # No marker: the failure was cmake's own (a bad argument, a missing
        # generator), and those speak at the end.
        printf '  [%s] build failed; last 60 lines of its output:\n' "$SCE_GATE_SLUG" >&2
        tail -60 "$log" >&2
    fi
    _sce_gate_say_generated_cxx "$dir"
    return 1
}

# The note of the build that is running, in the file the runner hands each
# gate (`SCE_GATE_BUILD_NOTE`, scripts/gate): the absolute path of the build's
# log while it runs, and nothing once it has ended. A gate that ends while a
# build runs, by a signal or with the machine that ran it, says nothing of its
# own; the runner reads the note and shows the last lines of that log
# (`gate_end_report`, scripts/lib/gate_end.sh). No note is kept where no
# runner handed a file.
_sce_gate_build_note() {
    [[ -n "${SCE_GATE_BUILD_NOTE:-}" ]] || return 0
    if [[ -z "$1" ]]; then
        : >"$SCE_GATE_BUILD_NOTE" 2>/dev/null || true
    elif [[ "$1" == /* ]]; then
        printf '%s\n' "$1" >"$SCE_GATE_BUILD_NOTE" 2>/dev/null || true
    else
        printf '%s\n' "$PWD/$1" >"$SCE_GATE_BUILD_NOTE" 2>/dev/null || true
    fi
    return 0
}

# The directory of the cgroup this run is in, where the kernel counts its
# memory there, and nothing elsewhere: a machine without cgroup v2, or a run in
# the root of it. In an image that is the container's own, so it holds the
# compile cache's server, which runs the compiles, and no other run.
_sce_gate_own_cgroup() {
    local line dir
    [[ -r /proc/self/cgroup ]] || return 0
    while IFS= read -r line; do
        [[ "$line" == 0::* ]] || continue
        dir="/sys/fs/cgroup${line#0::}"
        dir="${dir%/}"
        if [[ -r "$dir/memory.current" && -r "$dir/memory.stat" ]]; then
            printf '%s\n' "$dir"
        fi
        return 0
    done </proc/self/cgroup
}

# The memory, in MiB, the processes of the cgroup `$1` hold and cannot be made
# to give back: anonymous and shared pages. Not `memory.peak`, which counts the
# files read and written as well: the kernel drops those when memory is short,
# and on a machine with room it keeps every object file of a build, so that
# figure comes near the machine's own for a build that fits many times over.
_sce_gate_memory_held() {
    local key value held=0
    while read -r key value; do
        case "$key" in
            anon | shmem) held=$(( held + value )) ;;
        esac
    done <"$1/memory.stat"
    printf '%d\n' $(( held / 1048576 ))
}

# MiB as GiB with one digit after the point.
_sce_gate_gib() {
    printf '%d.%d' $(( $1 / 1024 )) $(( $1 % 1024 * 10 / 1024 ))
}

# The build's progress lines from its output on stdin: the first, and then one
# whenever `SCE_GATE_BUILD_PROGRESS_S` seconds (60 unless set) have passed,
# each with the time it was printed.
#
# And at the end what the build held in memory: the most that the cgroup `$2`
# held at a reading, one a second, with the jobs `$1` it was asked for. So a
# line is waited for no longer than that where there is a cgroup to read. What
# `read` gives back when its time is over is the start of a line that is still
# being written, kept for the rest of it. Without a cgroup it waits as long as
# it takes (the bash of macOS does not say a timeout from the end of the
# input) and the end says that nothing was read.
_sce_gate_build_progress() {
    local jobs="$1" cgroup="${2:-}"
    local every="${SCE_GATE_BUILD_PROGRESS_S:-60}" line start="" status
    local last=$(( SECONDS - every ))
    local limit=() read_at=-1 held=0 most=0
    [[ -n "$cgroup" ]] && limit=(-t 1)
    while true; do
        status=0
        IFS= read -r ${limit[@]+"${limit[@]}"} line || status=$?
        if [[ -n "$cgroup" ]] && (( SECONDS != read_at )); then
            read_at=$SECONDS
            held="$(_sce_gate_memory_held "$cgroup")" || held=0
            (( held > most )) && most=$held
        fi
        if (( status > 128 )); then
            start+="$line"
            continue
        fi
        (( status == 0 )) || break
        line="$start$line"
        start=""
        [[ "$line" == \[*\]\ * ]] || continue
        (( SECONDS - last >= every )) || continue
        last=$SECONDS
        printf '  [%s] %s %s\n' "${SCE_GATE_SLUG:-gate}" "$(date -u +%H:%M:%SZ)" \
            "${line:0:200}" >&2
    done
    _sce_gate_build_memory "$jobs" "$cgroup" "$most"
}

# One line of what a build held in memory: `$1` jobs, the most `$3` MiB the
# cgroup `$2` held.
_sce_gate_build_memory() {
    local slug="${SCE_GATE_SLUG:-gate}" key value machine=0
    if [[ -z "$2" ]]; then
        printf '  [%s] build memory: %s job(s) at a time; this run is in no cgroup that says what it held\n' \
            "$slug" "$1" >&2
        return 0
    fi
    while read -r key value _; do
        [[ "$key" == MemTotal: ]] || continue
        machine=$(( value / 1024 ))
        break
    done </proc/meminfo
    printf '  [%s] build memory: %s job(s) at a time held at most %s GiB at once, of the %s GiB this machine has\n' \
        "$slug" "$1" "$(_sce_gate_gib "$3")" "$(_sce_gate_gib "$machine")" >&2
}

# ── A gate's build tree is a build cache of the checkout ──
#
# Every CMake tree a gate builds in is a directory of the checkout that git
# ignores (`build`, `build_*`), kept from one run to the next, and tagged as a
# cache (`sce_cachedir_tag`, scripts/lib/cachedir_tag.sh). Two readers depend
# on the pair:
#   * the build itself: a tree kept in the checkout slot a build machine reuses
#     is built incrementally, where a `mktemp -d` tree was configured and built
#     from nothing on every run. Measured 2026-11-24: `ecma262-lowered-cpp`
#     spent 6m44s configuring and 7m33s building its one target in a scratch
#     tree on a hosted runner, and 381.7s on a build machine;
#   * bx, which runs a check whose key is narrowed to its inputs in a copy of
#     those inputs and links into it the checkout's build caches, the ignored
#     directories that carry this tag (bx RFC 0020 5.2, RFC 0026 4.5). An
#     untagged tree is not linked, so a narrowed unit would build cold.
# The contents are regenerable by definition, which is what lets a tree whose
# generator no longer matches be emptied instead of refused (below).
sce_gate_build_cache() {
    sce_cachedir_tag "$1" \
        "A build tree of the scxml-core-engine gates (scripts/gates/lib.sh)." \
        "Regenerable; bx links it into the copies narrowed checks run in."
}

# ── The C++ a gate's tree generates is compiled as the generator writes it ──
#
# `sce-codegen` runs clang-format over the C++ it writes, for whoever reads it
# (docs/SCE_CODEGEN_DETERMINISM.md §9), and in the trees the gates build nobody
# does: a tree compiles its generated C++, and none of its tests compares the
# text. On 2026-12-27 the formatter was 29.5 of the 48.9 seconds that generating
# 253 of a tree's documents took, and 55.5 of 55.9 for the slowest. So every tree
# a gate configures here takes this argument, and so does the build of bx.toml,
# which configures `build` as well: where the two differed, each would write
# every generated file again after the other. A gate that judges what a consumer
# is given leaves the default (`install-consumer`, the embedded package).
# `every_tree_the_gates_configure_generates_without_the_formatter`
# (sce-repository-tests/tests/ctest_lane_partition.rs) holds each configure to
# one of the two.
#
# A tree configured before is not told: its verdict is the same either way, and
# another text would have it compile everything again.
SCE_GATE_GENERATED_CXX=(-DSCE_FORMAT_GENERATED=OFF)

# What a person reads who has a compiler's message about a line of it: how to see
# that file formatted. Said by `sce_gate_build` when a build fails.
_sce_gate_say_generated_cxx() {
    [[ -f "$1/CMakeCache.txt" ]] || return 0
    [[ "$(_sce_gate_cache_value "$1" SCE_FORMAT_GENERATED)" == OFF ]] || return 0
    printf '  [%s] the C++ this tree generated is as the generator writes it, not formatted; to read a file of it formatted: clang-format-19 --style=file:tools/codegen/default.clang-format <file>\n' \
        "${SCE_GATE_SLUG:-gate}" >&2
}

# Configure `<source>` into the kept build tree `<dir>` with Ninja where it is
# installed (the platform default otherwise), `SCE_GATE_GENERATED_CXX` (above) and
# the further cmake arguments given. A tree an earlier configure made with the other generator is emptied
# first: CMake refuses to change a tree's generator ("Does not match the
# generator used previously"), and the tree is a cache (above). The configure's
# output goes to `<dir>/sce_gate_configure.log`; the status is cmake's.
sce_gate_configure_tree() {
    local source="$1" dir="$2"
    shift 2
    local generator=""
    command -v ninja >/dev/null 2>&1 && generator="Ninja"
    local cached="" program=""
    if [[ -f "$dir/CMakeCache.txt" ]]; then
        cached="$(sed -n 's/^CMAKE_GENERATOR:INTERNAL=//p' "$dir/CMakeCache.txt")"
        program="$(sed -n 's/^CMAKE_MAKE_PROGRAM:[A-Z]*=//p' "$dir/CMakeCache.txt")"
        if [[ -n "$generator" && "$cached" != "$generator" ]] \
                || [[ -z "$generator" && "$cached" == "Ninja" ]]; then
            sce_gate_step "emptying $dir: configured with '$cached', this run configures with '${generator:-the default generator}'"
            find "$dir" -mindepth 1 -maxdepth 1 ! -name CACHEDIR.TAG -exec rm -rf {} +
        # A tree records the path of the program that builds it, and a tree
        # configured on another machine, or outside the image a gate runs in,
        # names one this run does not have: cmake then refuses the configure
        # ("Running '<path>' '--version' failed"). Such a tree cannot be built
        # here, whatever its generator, so it is configured again.
        elif [[ -n "$program" && ! -x "$program" ]]; then
            sce_gate_step "emptying $dir: configured to build with '$program', which this run does not have"
            find "$dir" -mindepth 1 -maxdepth 1 ! -name CACHEDIR.TAG -exec rm -rf {} +
        fi
    fi
    sce_gate_build_cache "$dir" || return 1
    local args=(-S "$source" -B "$dir")
    [[ -n "$generator" ]] && args+=(-G "$generator")
    args+=("${SCE_GATE_GENERATED_CXX[@]}")
    _sce_gate_tree_register "$dir" cmake "${args[@]}" "$@"
    cmake "${args[@]}" "$@" >"$dir/sce_gate_configure.log" 2>&1
}

# Register a cleanup command to run when the gate exits, for any reason.
# Gates that start a server or a scratch directory use this instead of
# their own `trap`, because a second `trap ... EXIT` silently replaces the
# first — which is how a background HTTP server outlived its gate before
# the hook composed its cleanups into one function.
SCE_GATE_CLEANUPS=()
sce_gate_on_exit() { SCE_GATE_CLEANUPS+=("$1"); }

# ── A gate that ends red without a verdict says what it ended on ──
#
# Every verdict a gate gives ends it with an `exit` it asks for, after the
# words that say why (`sce_gate_fail`, `sce_gate_cannot_run`, `sce_gate_skip`,
# or the gate's own). A gate that ends red on any other command ended where
# `set -e` or `set -u` (top of this file) met a command whose failure no check
# of the gate reads, and said nothing: the runner printed its FAILED line under
# the gate's last progress line, with no cause. Measured 2026-12-20: five jobs
# of `cpp-thread-safe` and `cpp-thread-safe-suites` on three commits of main
# (156151327837, 156158369845, 156197591000, 156274193121, 156306264732) ended
# so right after their build, on the read of a file only root may read in
# `sce_gate_tsan_start`. The EXIT trap sees the command the shell ended on
# (`BASH_COMMAND`) and the functions it was in, but not the line inside the
# innermost one, so the function and the place it was called from are said.
#
# Usage: _sce_gate_say_unchecked_end <status> <command>, from the EXIT trap
# alone: the frames read below start at the trap's caller.
_sce_gate_say_unchecked_end() {
    local rc="$1" command="$2" i=2 where="" defined caller
    case "$command" in
        exit | "exit "*) return 0 ;;
    esac
    # FUNCNAME[0] is this function and FUNCNAME[1] the trap's; from 2 on each
    # is a function the gate was in, defined in BASH_SOURCE[i] and called from
    # BASH_SOURCE[i+1] at line BASH_LINENO[i], down to the script (`main`).
    while (( i < ${#FUNCNAME[@]} )) && [[ "${FUNCNAME[i]}" != main ]]; do
        defined="${BASH_SOURCE[i]:-?}"
        caller="${BASH_SOURCE[i+1]:-?}"
        where="$where
    in ${FUNCNAME[i]} (${defined#"$SCE_REPO_ROOT"/}), called from ${caller#"$SCE_REPO_ROOT"/}:${BASH_LINENO[i]:-?}"
        i=$(( i + 1 ))
    done
    if [[ -z "$where" ]]; then
        defined="${BASH_SOURCE[i]:-$_SCE_GATE_SCRIPT}"
        where="
    at the top level of ${defined#"$SCE_REPO_ROOT"/}"
    fi
    printf '\nERROR gate[%s]: ended with status %s on a command no check of the gate reads, not on a verdict of its own (set -e ends a gate where such a command fails):\n    %s%s\n' \
        "$SCE_GATE_SLUG" "$rc" "$command" "$where" >&2
}

_sce_gate_run_cleanups() {
    local rc=$? c ended_with
    # The command the gate ended on, read before anything here runs another.
    local ended_on="$BASH_COMMAND"
    ended_with="$rc"
    if (( rc != 0 )); then
        _sce_gate_say_unchecked_end "$rc" "$ended_on" || true
    fi
    _sce_gate_parts_end "$rc" || rc=$?
    # A script run by itself ends red with what reproduces its failure (3 is
    # "could not run", which claims nothing about the tree to reproduce).
    if (( _SCE_GATE_REPRO_OWN )); then
        if (( rc != 0 && rc != 3 )) && [[ -s "$SCE_GATE_REPRO_FILE" && -f "$SCE_GATE_REPRO_PY" ]]; then
            python3 -I "$SCE_GATE_REPRO_PY" report --slug "$SCE_GATE_SLUG" \
                --file "$SCE_GATE_REPRO_FILE" --fallback "bash $_SCE_GATE_SCRIPT" >&2 || true
        fi
        rm -f "$SCE_GATE_REPRO_FILE"
    fi
    for c in "${SCE_GATE_CLEANUPS[@]:-}"; do
        [[ -n "$c" ]] && eval "$c" || true
    done
    # The status the script ended with stands unless this ends it with another,
    # as the parts that did not pass do.
    (( rc == ended_with )) || exit "$rc"
    # An EXIT trap's final status becomes the script's exit status; a
    # cleanup that legitimately returns non-zero must not turn a passing
    # gate into a failing one.
    return 0
}
trap _sce_gate_run_cleanups EXIT

# ── A gate of several judgements says every one that is red ────────
#
# A gate that makes one judgement after another ended at the first that was red
# and said nothing of the rest, as `cargo test` does at the first program that
# fails. `forge-go` holds seven suites, and while its first was red no hosted
# run said how the queue does under the race detector. So a judgement that stands
# on its own is a part of its gate:
#
#   sce_gate_parts <name>...
#       runs the functions `part_<name>`, one after another;
#   sce_gate_part <name> <command> [argument]...
#       runs a part that is no such function, or one with arguments.
#
# Where a part does not pass, the gate ends with its status, as it does without
# parts. With SCE_GATE_NO_FAIL_FAST set it goes on to the next, and when its
# script ends it names each part that did not pass and is red.
#
# A part runs in a shell of its own, and what it sets, the directory it changes
# into and what it registers for its exit end with it. So it stands on what the
# script made before its parts and on nothing another part made: what needs
# another judgement's outcome is in the part of that one, after it, or, where it
# needs that of several, after `sce_gate_parts_passed`. A skip, a check that
# cannot run and `sce_gate_judged` end the part and not the gate. A part may have
# parts.
#
# The status of a call decides nothing, so a part is a command of its own, never
# before a `||` nor in a condition, itself or a function it is called in: bash
# heeds no `set -e` in what runs there, and the part would go on past a command
# that failed. A call from there is refused.
_SCE_GATE_PARTS_RED=()
_SCE_GATE_PARTS_UNRUN=()

sce_gate_parts() {
    local name
    for name in "$@"; do
        sce_gate_part "$name" "part_$name"
    done
}

sce_gate_part() {
    local name="$1" status
    shift
    set +e
    # Ends 1 where bash heeds the `set -e`, and 0 where it does not.
    ( set -e; false; true )
    status=$?
    (( status != 0 )) || sce_gate_fail "its part $name is run before a || or in a condition, where bash heeds no set -e (\"A gate of several judgements\", scripts/gates/lib.sh)"
    (
        set -e
        _SCE_GATE_PARTS_RED=()
        _SCE_GATE_PARTS_UNRUN=()
        # What reproduces its failure is reported once, by the gate.
        _SCE_GATE_REPRO_OWN=0
        SCE_GATE_CLEANUPS=()
        trap _sce_gate_run_cleanups EXIT
        "$@"
    )
    status=$?
    set -e
    (( status != 0 )) || return 0
    [[ -n "${SCE_GATE_NO_FAIL_FAST:-}" ]] || exit "$status"
    # 3 is "could not run", which claims nothing about the tree.
    if (( status == 3 )); then
        _SCE_GATE_PARTS_UNRUN+=("$name")
    else
        _SCE_GATE_PARTS_RED+=("$name")
    fi
}

# Whether every part this shell has run so far passed. For what is judged on what
# they all left, which a part that did not pass may have left out.
sce_gate_parts_passed() {
    (( ${#_SCE_GATE_PARTS_RED[@]} + ${#_SCE_GATE_PARTS_UNRUN[@]} == 0 ))
}

# Say which parts did not pass, each of which said why where it ended, and
# return the status they make of the one the script ended with, `$1`: a red part
# is the tree's whatever ended the script after it, and one that could not run
# leaves a script that is not red unjudged.
_sce_gate_parts_end() {
    local status="$1"
    if (( ${#_SCE_GATE_PARTS_UNRUN[@]} )); then
        sce_gate_error "${#_SCE_GATE_PARTS_UNRUN[@]} part(s) of it could not run, each for the reason it gave above:"
        printf '    %s\n' "${_SCE_GATE_PARTS_UNRUN[@]}" >&2
        (( status != 0 )) || status=3
    fi
    if (( ${#_SCE_GATE_PARTS_RED[@]} )); then
        sce_gate_error "${#_SCE_GATE_PARTS_RED[@]} part(s) of it are red, each for the reason it gave above:"
        printf '    %s\n' "${_SCE_GATE_PARTS_RED[@]}" >&2
        status=1
    fi
    return "$status"
}

# Whether this run is the unit of a plan that was given what the action `$1` of
# bx.toml makes ("What a unit is given ready made" in
# tools/git-hooks/gate_table.py). The runner says which (`SCE_GATE_USES`); a run
# by hand and a hosted lane were given nothing.
sce_gate_uses() {
    [[ " ${SCE_GATE_USES:-} " == *" $1 "* ]]
}

# Resolve the in-tree sce-codegen the way every other in-repo consumer
# does, rather than letting a gate reach for whatever is on PATH. A gate
# that measures "some installed binary against this tree's templates" is
# measuring a combination that never shipped.
sce_gate_codegen() {
    source "$SCE_REPO_ROOT/scripts/lib/sce_codegen.sh"
    sce_codegen_require "$SCE_REPO_ROOT"
}

# The same for a build that finds the generator itself, in the place cargo puts
# it: a CMake tree keeps the path it was configured with, so a generator this
# run was given in another place does not serve it.
sce_gate_codegen_built() {
    source "$SCE_REPO_ROOT/scripts/lib/sce_codegen.sh"
    sce_codegen_require_built "$SCE_REPO_ROOT"
}

# ── The generator names no machine ──
#
# The generator names no path of the machine that built it, so that two builds
# of one source in two accounts or two checkouts are the same bytes and a cache
# can hand one's output to the other (bx RFC 0084, 4.19: a unit is cut off by
# the digest of an action's output).
#
#   - Cargo's home appears nowhere in the file. Registry crates carried it in
#     every panic location and in their debug info until the gate library mapped
#     it (scripts/lib/reproducible_paths.sh).
#   - The checkout appears nowhere but in the debug info. The generator found
#     its templates, schemas and checkout from the path it was compiled in
#     until it searched from where it runs (sce-build/src/source_tree.rs). The
#     debug info keeps the checkout as its compilation directory, which no
#     stable flag maps without naming the checkout (the library says why), so
#     the check reads the file with its debug sections stripped.
#
# ELF only: `objcopy --strip-debug` is what separates the two readings, and the
# generator a cache keeps is built on Linux.
#
# The last check of `codegen-build`, of the program `cargo build` leaves. A
# landing makes the program once, for every unit that runs it, by a script that is
# no gate's (scripts/build_codegen_product.sh). That one looks for the same paths,
# with the same reader (`sce_paths_named_in`), before it hands the program out, and
# so judges this where a landing runs `codegen-build` for no gate or gives it the
# program (`judged_by` in that gate's entry).
#
# Usage: sce_gate_generator_names_no_machine [generator], by default the one
# cargo left in this checkout (`sce_codegen_built`). It ends the gate where the
# generator names a path, cannot be read, or is no ELF file's.
sce_gate_generator_names_no_machine() {
    local codegen="${1:-}" stripped named found=0
    local -a cargo_homes
    if [[ "$(uname -s)" != Linux ]]; then
        sce_gate_skip "the generator is built, and the paths it names are not checked: the check reads an ELF file, and this host is $(uname -s)."
    fi
    [[ -n "${SCE_CARGO_HOME_MAPPED:-}" ]] \
        || sce_gate_fail "Cargo's home was not mapped for this build (scripts/lib/reproducible_paths.sh said why above), so sce-codegen carries it"
    if [[ -z "$codegen" ]]; then
        source "$SCE_REPO_ROOT/scripts/lib/sce_codegen.sh"
        codegen="$(sce_codegen_built "$SCE_REPO_ROOT")" \
            || sce_gate_fail "the build left no sce-codegen to check"
    fi
    command -v objcopy >/dev/null 2>&1 \
        || sce_gate_cannot_run "no objcopy (binutils) to strip the debug info of $codegen with"
    stripped="$(mktemp)"
    sce_gate_on_exit "rm -f '$stripped'"
    objcopy --strip-debug "$codegen" "$stripped" \
        || sce_gate_cannot_run "objcopy could not strip the debug info of $codegen"

    IFS=: read -r -a cargo_homes <<<"$SCE_CARGO_HOME_MAPPED"
    named="$(sce_paths_named_in "$codegen" "${cargo_homes[@]}")" \
        || sce_gate_cannot_run "could not read $codegen"
    if [[ -n "$named" ]]; then
        sce_gate_error "$codegen names Cargo's home (${named//$'\n'/, }): a crate was compiled without the mapping of scripts/lib/reproducible_paths.sh"
        found=1
    fi
    named="$(sce_paths_named_in "$stripped" "$SCE_REPO_ROOT" "$(pwd -P)")" \
        || sce_gate_cannot_run "could not read $stripped"
    if [[ -n "$named" ]]; then
        sce_gate_error "$codegen names the checkout (${named//$'\n'/, }) outside its debug info: a path fixed at compile time (env!(\"CARGO_MANIFEST_DIR\"), file!() of a file outside the workspace, include!() of a build script's output) reached what it carries"
        found=1
    fi
    ((found == 0)) || exit 1
}

# Judge the inbox histories a runtime's inbox conformance test wrote into a
# directory (docs/adr/0147, D3) with the command every runtime's inbox histories
# are judged by, against docs/formal/InboxService.tla, and hold their count:
#
#   sce_gate_judge_inbox_histories <directory> <minimum> <what>
#
# The test writes one history a recorded run where SCE_INBOX_HISTORY_DIR names,
# and the gate empties that directory before the run, so a file left by an
# earlier run is never judged in place of one this run did not write. The count
# is held as well as the verdict: a recorder that wrote fewer histories than it
# records would otherwise pass, and an empty glob would hand the command
# nothing to refuse. The CMake runtimes judge theirs with
# tests/forge/conformance/check_inbox_histories.cmake, for the same reasons.
sce_gate_judge_inbox_histories() {
    local dir="$1" minimum="$2" what="$3" histories=()
    shopt -s nullglob
    histories=("$dir"/*.json)
    shopt -u nullglob
    (( ${#histories[@]} >= minimum )) \
        || sce_gate_fail "$what inbox histories: ${#histories[@]} written, expected at least $minimum"
    "$(sce_gate_codegen)" check-inbox-history "${histories[@]}" \
        || sce_gate_fail "$what inbox histories are not linearizable to docs/formal/InboxService.tla"
    sce_gate_step "${#histories[@]} $what inbox histories judged, all linearizable"
}

# Start the W3C BasicHTTP fixture server for the caller, and stop it when the
# gate exits.
#
# Several conformance arms need it — the Rust workspace suite, the Go suite,
# and any other backend running the W3C SCXML C.2 fixtures (test_201, _509,
# _513, _518-520, _532, _534, _567), which issue real HTTP POSTs and fail on
# connection-refused. Each CI job starts its own copy; a gate that mirrors one
# of those jobs has to do the same, and doing it here rather than in each gate
# is what keeps the settle window, the failure message and the cleanup from
# being written three times and drifting.
#
# WHERE the listener answers is not decided here. Its path is read from
# `tests/w3c/basic_http_test_endpoint.h`, the header the compiled runners
# include, and its port is the one the caller named in SCE_W3C_HTTP_PORT or
# else one the kernel assigns: the endpoint has no default port. The gate
# EXPORTS the port the server bound, because the suites it starts the server for
# run runners that read it — a gate that bound one port and let its children
# address another would fail every fixture for a reason that has nothing to do
# with the backend.
#
# The C++ suite does not need this: its in-process listeners and its C11
# fixture each take a port of their own. That is the reason this is a call a
# gate makes rather than something the runner does for everyone.
#
# Answers into SCE_GATE_HTTP_FIXTURE_PID rather than onto stdout, because the
# obvious `pid="$(_sce_gate_http_fixture_start)"` would put `sce_gate_fail`
# inside a command substitution — where its `exit` ends the subshell and the
# caller reads on with an empty pid. A helper whose refusal cannot stop its
# caller is worse than no helper.
SCE_GATE_HTTP_FIXTURE_PID=""
SCE_GATE_HTTP_FIXTURE_CLEANUP_ARMED=""

# The port the gate's CALLER named, read once when this file is sourced and
# before any fixture start exports one of its own. Named, it is the port the
# fixture holds or the gate refuses. Not named, the fixture takes a port the
# kernel says is free and the runners are pointed at it: a build machine is
# shared, and on 2026-10-20 another program held 127.0.0.1:8080 on one, so a
# gate that always bound the header's default could not run there at all.
SCE_GATE_HTTP_PORT_NAMED="${SCE_W3C_HTTP_PORT:-}"

# Stop whatever is up when the gate exits — registered once, and DEFERRED.
#
# The command is `eval`ed at exit, so it reads the variable then rather than
# baking a number in at registration. Both properties are load-bearing for the
# scoped form below, which starts and stops a server per round: a per-round
# registration would leave the gate exiting with a list of kills for pids that
# finished rounds ago, and a pid the kernel has since handed to somebody else is
# a gate that kills an unrelated process on its way out.
_sce_gate_http_fixture_arm_cleanup() {
    [[ -z "$SCE_GATE_HTTP_FIXTURE_CLEANUP_ARMED" ]] || return 0
    SCE_GATE_HTTP_FIXTURE_CLEANUP_ARMED=1
    sce_gate_on_exit '[[ -z "$SCE_GATE_HTTP_FIXTURE_PID" ]] || kill "$SCE_GATE_HTTP_FIXTURE_PID" 2>/dev/null'
}

_sce_gate_http_fixture_start() {
    command -v node >/dev/null 2>&1 \
        || sce_gate_fail "node.js required for the W3C HTTP fixture server (apt install nodejs)"

    # One listener per gate, whichever entry point asked for it. Mixing the two
    # forms would leave the gate-wide server orphaned the moment a scoped round
    # cleared the variable, and an orphan on the endpoint is what the next suite
    # fails to bind against. Refused rather than reconciled: a gate wanting both
    # is asking for something neither form means.
    [[ -z "$SCE_GATE_HTTP_FIXTURE_PID" ]] \
        || sce_gate_fail "a W3C HTTP fixture server is already up for this gate (pid $SCE_GATE_HTTP_FIXTURE_PID). Use sce_gate_http_fixture_server for a gate-wide one or sce_gate_with_http_fixture_server per command, not both."

    local port path log
    # Sourced HERE, not at file scope: `gate_registry_contract` materialises a
    # SUBSET of the tree into a temp dir and runs the gates there, so a
    # top-level source of a file that subset does not carry kills every gate
    # before it starts. `sce_gate_codegen_require` sources its own library the
    # same way, and that sibling is the contract.
    source "$SCE_REPO_ROOT/scripts/lib/sce_http_endpoint.sh"
    if [[ -n "$SCE_GATE_HTTP_PORT_NAMED" ]]; then
        port="$(SCE_W3C_HTTP_PORT="$SCE_GATE_HTTP_PORT_NAMED" sce_http_endpoint_port "$SCE_REPO_ROOT")" \
            || sce_gate_fail "could not resolve the W3C BasicHTTP fixture endpoint port"
    else
        port=0
    fi
    path="$(sce_http_endpoint_path "$SCE_REPO_ROOT")" \
        || sce_gate_fail "could not resolve the W3C BasicHTTP fixture endpoint path"
    SCE_GATE_HTTP_FIXTURE_PATH="$path"

    log="$(mktemp)"
    sce_gate_on_exit "rm -f '$log'"
    node "$SCE_REPO_ROOT/tests/w3c/standalone_http_server.js" "$port" "$path" >"$log" 2>&1 &
    SCE_GATE_HTTP_FIXTURE_PID=$!
    _sce_gate_http_fixture_arm_cleanup

    # Wait for the server's own `[READY] port=<n>`, not for a timer and not for
    # a connection.
    #
    # A timer was first: `sleep 1` and `kill -0`, which node answers yes to long
    # before it has bound the port (measured through
    # `the_gate_starts_the_declared_service_for_that_round_and_no_other`, red on
    # the two pushes that ran a full workflow set beside it). A connect probe to
    # `localhost` came next, and it cannot tell WHOSE listener answered: on
    # 2026-10-20 another program held 127.0.0.1:8080 on a build machine, this
    # server died of EADDRINUSE, the probe connected to the other program, the
    # gate said the fixture was up, and thirteen Go HTTP tests failed against a
    # server that was not this one. The line is written by this server and no
    # other, and only after it holds every address `localhost` resolves to
    # (standalone_http_server.js says why each one), so it is the answer to the
    # question the probe could only approximate.
    #
    # The liveness check stays inside the loop so a server that dies during
    # startup fails with its own log, which names the address it could not take.
    local deadline=$(( SECONDS + 30 )) ready
    until ready="$(sed -n 's/^\[READY\] port=\([0-9]\{1,5\}\)$/\1/p' "$log")" && [[ -n "$ready" ]]; do
        if ! kill -0 "$SCE_GATE_HTTP_FIXTURE_PID" 2>/dev/null; then
            cat "$log" >&2
            sce_gate_fail "W3C HTTP fixture server failed to start (its log above names the address it could not hold)"
        fi
        if (( SECONDS >= deadline )); then
            cat "$log" >&2
            sce_gate_fail "W3C HTTP fixture server did not report [READY] within 30s"
        fi
        sleep 0.2
    done
    export SCE_W3C_HTTP_PORT="$ready"
    sce_gate_step "W3C HTTP fixture server up on localhost:${ready}${path}"
}

# Give the environment back the port the caller named, or none: a port the
# fixture took for itself means nothing once that fixture is stopped, and a
# later round that starts its own listener (a ctest round's CMake fixture)
# must not read it as one it was told to use.
_sce_gate_http_fixture_release_port() {
    if [[ -n "$SCE_GATE_HTTP_PORT_NAMED" ]]; then
        export SCE_W3C_HTTP_PORT="$SCE_GATE_HTTP_PORT_NAMED"
    else
        unset SCE_W3C_HTTP_PORT
    fi
}

# The whole gate needs it: start once, stop at exit.
sce_gate_http_fixture_server() {
    _sce_gate_http_fixture_start
}

# ONE command needs it: start, run, stop, and answer with the command's own
# status.
#
# The scoped form exists because a listener belongs to the rounds that asked for
# it. `mutation-rounds` runs several rounds in one invocation and only some of
# them want a listener on the endpoint; the rest drive ctest, where the C11
# BasicHTTP entries bring up their own copy through the `w3c_c_http_server`
# CMake fixture (backends/c/tests/CMakeLists.txt) and the C++ W3C runner binds a
# port itself. Each takes a port of its own, but a round that did not ask for
# this one must not find SCE_W3C_HTTP_PORT pointing at it: an in-process
# listener told that port would bind it exactly and collide.
#
# The exit cleanup armed by the start covers the path this function's own stop
# cannot: a gate interrupted mid-round (Ctrl-C, a cancelled CI job) never
# reaches the line below, and a fixture server that outlives its gate is what
# the next suite trips over. Clearing the pid after stopping is what keeps the
# two from both firing.
sce_gate_with_http_fixture_server() {
    _sce_gate_http_fixture_start
    local pid="$SCE_GATE_HTTP_FIXTURE_PID"

    local rc=0
    "$@" || rc=$?

    # `wait` before returning, so the port is released before the caller's next
    # round asks for it. `kill` only delivers the signal.
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    SCE_GATE_HTTP_FIXTURE_PID=""
    _sce_gate_http_fixture_release_port
    return "$rc"
}

# Resolve the main CMake tree into SCE_MAIN_BUILD_DIR, configuring it when it
# is not ready, and refuse a tree configured for a build type CI never builds.
#
# Three gates judge this one directory — the C++ conformance suite, the C11 arm
# and the rest of the ctest suite — and each carried its own copy of this
# block. The copies had already diverged: `w3c-cpp` keys readiness on the
# GENERATOR's own output file after measuring that a CI-restored cache carries
# `CMakeCache.txt` without `build.ninja`, while `w3c-c11` still keyed it on the
# cache alone and would send ninja into a directory it cannot build in. One
# reader means one answer, and it means the next fix lands for all three.
#
# Sets a variable rather than echoing one: `sce_gate_fail` exits, and an exit
# inside `$( )` ends the subshell while the caller carries on with an empty
# value — a gate that judges the empty string is worse than one that stops.
sce_main_build_dir() {
    SCE_MAIN_BUILD_DIR="${SCE_W3C_BUILD_DIR:-build}"
    sce_gate_build_cache "$SCE_MAIN_BUILD_DIR" \
        || sce_gate_fail "could not make $SCE_MAIN_BUILD_DIR, the main tree's build cache"
    # What configures this tree from a clean checkout, for the commands that
    # reproduce a failure in it: the script that runs this function alone.
    if [[ "$SCE_MAIN_BUILD_DIR" == build ]]; then
        _sce_gate_tree_register "$SCE_MAIN_BUILD_DIR" scripts/prepare_ctest_tree.sh
    else
        _sce_gate_tree_register "$SCE_MAIN_BUILD_DIR" env "SCE_W3C_BUILD_DIR=$SCE_MAIN_BUILD_DIR" \
            scripts/prepare_ctest_tree.sh
    fi

    # The generator this tree is built with, resolved before anything asks
    # CMake for anything.
    #
    # `cmake/SCEFindCodegen.cmake` searches `target/{debug,release}` and PATH
    # and stops with a FATAL_ERROR when it finds nothing, so a configure run in
    # a checkout that has no `target/` cannot succeed — and a configure is
    # exactly what this function does next. It was left to each caller to
    # remember: six workflows carry a "Build sce-codegen" step ahead of the gate
    # they run, and `mutation-rounds.yml` did not. Its ctest path was reached
    # for the first time in 34 commits on 2026-08-17 and died at
    # `SCEFindCodegen.cmake:55` before a round ran.
    #
    # Unconditional rather than inside the configure branch below, because a
    # ready tree needs the binary too: CI restores `build/CMakeCache.txt` from a
    # cache, the cache names a `SCE_CODEGEN` path from an earlier run, and every
    # generator call then fails with the empty error that module's header
    # describes. `sce_codegen_require_built` returns in one process when the
    # tree already holds a current binary, so the ready case pays nothing for
    # this. The one cargo built, not one the run was given: the configure and
    # the cache name that path, and nothing here hands them another.
    sce_gate_codegen_built >/dev/null \
        || sce_gate_fail "could not provide sce-codegen, which configuring $SCE_MAIN_BUILD_DIR requires"

    # The lane builds RelWithDebInfo under Ninja. A gate that judged a
    # differently configured binary would be reporting on something CI never
    # sees — the defect `forge-cpp` carried until its build type was pinned. An
    # existing tree is reused rather than reconfigured, because a developer's
    # build directory is theirs; the mismatch is reported with the command that
    # fixes it. The cache is read for the build type it records, which is a
    # claim about the tree being RIGHT rather than about it being READY.
    local configured
    if [[ -f "$SCE_MAIN_BUILD_DIR/CMakeCache.txt" ]]; then
        configured="$(sed -n 's/^CMAKE_BUILD_TYPE:STRING=//p' "$SCE_MAIN_BUILD_DIR/CMakeCache.txt")"
        if [[ "$configured" != "RelWithDebInfo" ]]; then
            sce_gate_fail "$SCE_MAIN_BUILD_DIR is configured CMAKE_BUILD_TYPE=${configured:-<unset>}; the lane builds RelWithDebInfo, so this tree would judge a different binary. Reconfigure with: cmake -B $SCE_MAIN_BUILD_DIR -DCMAKE_BUILD_TYPE=RelWithDebInfo -G Ninja"
        fi
    fi

    # The file the cache's OWN generator produces, not "any build file". This
    # tree carried a stale `Makefile` from an earlier Make-generator configure
    # next to a cache that names Ninja, so "either one is present" answered yes
    # for a directory ninja could not build in.
    # `|| true` because a tree that does not exist yet is the normal first run,
    # not an error — and without it this line ENDS the gate. An assignment
    # takes the exit status of its command substitution, `sed` exits 2 on a
    # missing file, and `set -e` at the top of this file turns that into a
    # silent death: no `sce_gate_fail`, no reason, just a non-zero gate.
    # Measured 2026-08-12 on the first CI run of the cpp-suite lane, which is
    # the only one that can start with no `build/` at all — the others' lanes
    # restore a CMake cache first, so all three carried this and only one hit
    # it.
    local generator generated
    generator="$(sed -n 's/^CMAKE_GENERATOR:INTERNAL=//p' "$SCE_MAIN_BUILD_DIR/CMakeCache.txt" 2>/dev/null || true)"
    case "$generator" in
        Ninja*) generated="$SCE_MAIN_BUILD_DIR/build.ninja" ;;
        "")     generated="" ;;
        *)      generated="$SCE_MAIN_BUILD_DIR/Makefile" ;;
    esac
    if [[ -z "$generated" || ! -f "$generated" ]]; then
        sce_gate_step "configuring $SCE_MAIN_BUILD_DIR (RelWithDebInfo, mirroring the lane)"
        local GENERATOR=()
        command -v ninja >/dev/null 2>&1 && GENERATOR=(-G Ninja)
        # `SCE_ENABLE_MESH=ON` because `cpp-suite` asserts a floor of 140
        # registered non-c11 cases and the mesh tests are most of them. The
        # option defaults OFF, so the configure written here could not reach
        # the floor the gate it serves demands: the gate only ever passed by
        # INHERITING a `build/` somebody had configured by hand, and reported
        # 59-of-287 the first time it had to make its own.
        # Measured 2026-08-14, after this tree's `build/` was deleted. The
        # same shape explains a build machine that had never been hand-
        # configured registering the same 59.
        # A gate whose verdict depends on how a directory was once configured
        # by a person is not a gate; the configure and the floor have to be
        # written next to each other.
        #
        # `SCE_DISPATCHER_GLIB=ON` for the same reason: the GLib dispatcher's
        # cases are registered only under it, it defaults OFF, and until
        # 2026-12-09 no tree a gate configured turned it on, so they ran
        # nowhere. GLib is in the host image every gate of this tree runs in
        # (OPTION_GUARDED_TESTS in tools/git-hooks/gate_registry.py).
        #
        # `SCE_ENABLE_NETNS_TESTS=ON` because the mesh's two-host cases are
        # registered only under it and it defaults OFF: while their harness
        # needed root and a network made once per boot, no tree a gate
        # configured turned it on and the cases ran nowhere. The harness now
        # makes its namespaces itself, in a user namespace
        # (tests/mesh/run_two_host_fixture.sh), and `cpp-suite` runs them.
        #
        # The configure's own output goes to `sce_gate_configure.log` in the
        # tree, the file `sce_gate_configure_tree` writes for the other trees,
        # where a lane can upload it: it takes minutes on a hosted runner (5m12s
        # in job 138540727626), most of them the generator's plans, and said
        # nothing of them. Its end is shown when it fails.
        if ! cmake -B "$SCE_MAIN_BUILD_DIR" -DCMAKE_BUILD_TYPE=RelWithDebInfo \
              -DBUILD_TESTS=ON -DSCE_ENABLE_MESH=ON -DSCE_DISPATCHER_GLIB=ON \
              -DSCE_ENABLE_NETNS_TESTS=ON "${SCE_GATE_GENERATED_CXX[@]}" \
              ${GENERATOR+"${GENERATOR[@]}"} -Wno-dev \
              >"$SCE_MAIN_BUILD_DIR/sce_gate_configure.log" 2>&1; then
            tail -40 "$SCE_MAIN_BUILD_DIR/sce_gate_configure.log" >&2
            sce_gate_fail "cmake configure (the whole output: $SCE_MAIN_BUILD_DIR/sce_gate_configure.log)"
        fi
    else
        # A tree configured before is reused, and its build system is brought up
        # to date with the sources here: the generator's own rule regenerates it
        # when a CMake input changed and returns at once when none did. A gate
        # that reads what the tree registers before it builds anything (ctest's
        # list, a shard's plan) would otherwise read the registrations of the
        # last configure: measured 2026-11-25, `w3c-cpp` counted 0 `w3c_cpp`
        # tests on a build machine whose tree predated the per-number programs,
        # because no build had yet regenerated it.
        local refresh=()
        case "$generator" in
            Ninja*) refresh=(ninja -C "$SCE_MAIN_BUILD_DIR" build.ninja) ;;
            *) refresh=(make -C "$SCE_MAIN_BUILD_DIR" cmake_check_build_system) ;;
        esac
        if ! "${refresh[@]}" >>"$SCE_MAIN_BUILD_DIR/sce_gate_configure.log" 2>&1; then
            tail -40 "$SCE_MAIN_BUILD_DIR/sce_gate_configure.log" >&2
            sce_gate_fail "bringing $SCE_MAIN_BUILD_DIR's build system up to date (the whole output: $SCE_MAIN_BUILD_DIR/sce_gate_configure.log)"
        fi
    fi
}

# Judge a run of the W3C runner by both of its verdicts: the JUnit report it
# wrote and the status it exited with. The runner is the C++ W3C programs, one
# per test number, whose reports `sce_gate_w3c_cpp_suite` (below) joins into
# one, and the status is theirs.
#
# Two builds of the one runner are judged this way, the native build (`w3c-cpp`)
# and the emscripten build under Node (`w3c-wasm`), and the rules are the
# runner's rather than either gate's, so they are written once.
#
# The exit status is the primary verdict, and the report is checked
# independently: a suite that reports failures while exiting 0 is the exact
# regression the C++ lane already shipped once (233 of 234 cases failing for
# three weeks under a green check), and a gate that trusted the exit status
# alone would not see it come back. The floor on the case count covers the
# other direction: a suite that registers nothing exits 0 with an empty report,
# which reads as success in both channels. The cases are registered from
# `tests/w3c/conformance/fixtures.json` through generated runners, so a
# registration that stops matching leaves the suite green on a fraction of
# itself.
#
# A case the runner did not run (a manual fixture with no verifier, or a BasicHTTP one under
# ThreadSanitizer) is marked `<skipped/>` and counted in the header's
# `skipped`, apart from both the passes and the failures: the floor is on the
# cases the report holds, since it guards the registration, and the cases
# said to have passed are the held ones less the skipped.
#
# Usage: sce_gate_judge_w3c_report <report.xml> <run log> <exit status> <floor>
# Fails the gate on any finding; on a pass it sets SCE_GATE_W3C_CASES to the
# number of cases that passed and SCE_GATE_W3C_SKIPPED to the number skipped.
SCE_GATE_W3C_CASES=0
SCE_GATE_W3C_SKIPPED=0
sce_gate_judge_w3c_report() {
    local xml="$1" log="$2" status="$3" floor="$4"

    [[ -f "$xml" ]] || {
        tail -n 30 "$log" >&2
        sce_gate_fail "the suite wrote no report — it died before finishing"
    }

    # One `<testsuites>` header carries the totals; the per-engine `<testsuite>`
    # elements repeat the attribute, so only the first line that has it is
    # read, and `sed` stops there rather than handing the rest to a pipe.
    local total failures errors skipped bad
    total="$(_sce_gate_w3c_report_attr "$xml" tests)"
    failures="$(_sce_gate_w3c_report_attr "$xml" failures)"
    errors="$(_sce_gate_w3c_report_attr "$xml" errors)"
    skipped="$(_sce_gate_w3c_report_attr "$xml" skipped)"
    total="${total:-0}"; failures="${failures:-0}"; errors="${errors:-0}"; skipped="${skipped:-0}"
    bad=$(( failures + errors ))

    if (( total < floor )); then
        sce_gate_fail "only $total W3C case(s) ran (expected at least $floor) — the suite reported on a smaller set than its name claims"
    fi

    if (( bad > 0 )); then
        grep -m 20 -E '<failure|<error' "$xml" >&2 || true
        sce_gate_fail "$bad of $total W3C case(s) failed"
    fi

    # Failures in the report and success in the exit status is the regression
    # above; checked in both directions so neither channel carries the verdict
    # alone.
    if (( status != 0 )); then
        tail -n 30 "$log" >&2
        sce_gate_fail "the suite exited $status while its report showed no failure — the two verdicts disagree"
    fi

    SCE_GATE_W3C_CASES=$(( total - skipped ))
    SCE_GATE_W3C_SKIPPED="$skipped"
}

_sce_gate_w3c_report_attr() {
    sed -n "/[^a-z]$2=\"[0-9]\{1,\}\"/{s/.*[^a-z]$2=\"\([0-9]\{1,\}\)\".*/\1/p;q;}" "$1"
}

# ── A tree built thread-safe, under ThreadSanitizer ────────────────────
#
# `cpp-thread-safe` and `cpp-thread-safe-suites` build the engine with
# SCE_THREAD_SAFE=ON and run what they build under ThreadSanitizer. Each keeps a
# tree of its own, scoped to the test families it runs, and the two trees
# differ in those families alone: one tree shared by both would be configured
# again whenever the other gate had run in it, and the larger configure of the
# second gate would be paid by every run of the first. Both configure, read
# back and start their programs here, so the two trees are one configuration.
#
# WHY A TREE OF ITS OWN: the definition SCE_THREAD_SAFE makes is PUBLIC on
# sce_base, so the option is a property of the whole tree, as SCE_SCRIPT_ENGINE
# is for `ecma262-lowered-cpp`; and ThreadSanitizer is a setting of the whole
# program (ENABLE_TSAN in the root CMakeLists.txt, which acts on a Debug tree
# only). The families a tree registers (SCE_TEST_FAMILIES,
# cmake/SCETestFamilies.cmake) keep every other suite unconfigured, unplanned
# and unbuilt there. The tree is kept between runs as a build cache, as
# `build_lua` is.
#
# Usage: sce_gate_thread_safe_tree <build dir> <families>
#   <build dir>  a `build_*` leaf .gitignore names (the root CMakeLists refuses
#                a build directory whose leaf is not `build` or `build_*`)
#   <families>   the test families the tree registers, as a CMake list
# Fails the gate when the configure fails, or when the tree's cache holds
# another configuration than the one asked for.
sce_gate_thread_safe_tree() {
    local dir="$1" families="$2" codegen
    # The root configure resolves the generator (cmake/SCEFindCodegen.cmake),
    # so it is resolved the way every other in-tree consumer resolves it.
    codegen="$(sce_gate_codegen)" \
        || sce_gate_fail "could not provide sce-codegen, which the configure of the main project needs"

    sce_gate_step "configuring $dir: SCE_THREAD_SAFE=ON, ThreadSanitizer, the test families $families"
    sce_gate_configure_tree "$SCE_REPO_ROOT" "$dir" \
          -DCMAKE_BUILD_TYPE=Debug \
          -DENABLE_TSAN=ON \
          -DSCE_THREAD_SAFE=ON \
          -DSCE_TEST_FAMILIES="$families" \
          -DBUILD_EXAMPLES=OFF \
          -DSCE_CODEGEN="$codegen" \
        || { tail -40 "$dir/sce_gate_configure.log" >&2; sce_gate_fail "SCE_THREAD_SAFE=ON configure of $dir"; }

    # What the configure decided, read back from the cache rather than assumed
    # from the arguments: a kept tree, or a cache restored by CI, could hold
    # other values, and the gate would then describe a tree that does not exist.
    local safe tsan type registered
    safe="$(_sce_gate_cache_value "$dir" SCE_THREAD_SAFE)"
    tsan="$(_sce_gate_cache_value "$dir" ENABLE_TSAN)"
    type="$(_sce_gate_cache_value "$dir" CMAKE_BUILD_TYPE)"
    registered="$(_sce_gate_cache_value "$dir" SCE_TEST_FAMILIES)"
    [[ "$safe" == ON ]] \
        || sce_gate_fail "$dir is configured with SCE_THREAD_SAFE='$safe', not ON: the queue would be built without its lock"
    [[ "$tsan" == ON && "$type" == Debug ]] \
        || sce_gate_fail "$dir is configured with ENABLE_TSAN='$tsan' and CMAKE_BUILD_TYPE='$type'; ThreadSanitizer is built only with ENABLE_TSAN=ON in a Debug tree"
    [[ "$registered" == "$families" ]] \
        || sce_gate_fail "$dir registers the test families '$registered', not '$families'"
}

# The value <name> holds in the CMake cache of the tree <dir>, whatever its type.
_sce_gate_cache_value() {
    sed -n "s/^$2:[A-Z]*=//p" "$1/CMakeCache.txt"
}

# The command a gate's tests are started under, read by the runs of this file
# that start a tree's programs (`sce_gate_w3c_cpp_suite`). Empty, but for
# ThreadSanitizer's programs, which `sce_gate_tsan_start` has started with its
# options and, where the machine allows it, with address randomisation off.
SCE_GATE_RUN_UNDER=()

# Usage: sce_gate_tsan_start <program> <list file> [<argument>...]
#
# Hold <program> to being ThreadSanitizer's, find how this machine starts one,
# and leave the list of the cases it holds in <list file>: the program is asked
# for `--gtest_list_tests` with the arguments given (a `--gtest_filter`, say).
# Sets SCE_GATE_RUN_UNDER for every program of the tree, since the reason a
# program cannot start is the machine's and not the program's. Ends the gate
# with 3 (it cannot run) when ThreadSanitizer cannot start here at all.
sce_gate_tsan_start() {
    local program="$1" list="$2"
    shift 2

    # The program is ThreadSanitizer's, or a run would judge a program that
    # reports no race at all. An instrumented module calls the runtime's
    # initialiser from its constructor, under GCC and Clang alike. The symbols
    # are read whole before they are searched: `nm | grep -q` is a race under
    # pipefail, `grep` closing the pipe while `nm` still writes.
    local symbols
    symbols="$(nm "$program")" \
        || sce_gate_fail "could not read the symbols of $program"
    grep -q '__tsan_init' <<<"$symbols" \
        || sce_gate_fail "$program is not compiled with ThreadSanitizer (no __tsan_init): the -fsanitize=thread of ENABLE_TSAN did not reach it"

    # halt_on_error: the first race ends the program, non-zero, with its report.
    # ignore_noninstrumented_modules: the system's libraries are not built with
    # ThreadSanitizer, and their accesses are not the engine's. A part of the
    # command the tests are started under, so that the command a red gate ends
    # with starts the one test that failed with them too.
    local options="TSAN_OPTIONS=halt_on_error=1:second_deadlock_stack=1:ignore_noninstrumented_modules=1"

    # WHERE ThreadSanitizer CAN START. Its runtime keeps its shadow memory at
    # fixed addresses and refuses to start when the kernel has placed a mapping
    # where it does not expect one ("unexpected memory mapping"; a newer runtime
    # says its "memory layout is incompatible"), which a kernel randomising mmap
    # with more bits than the runtime knows (vm.mmap_rnd_bits above 28) does to
    # SOME starts and not others: each start is its own draw of the layout.
    # Measured 2026-09-25 on the build machine (scripts/build_tsan.sh), every
    # program died so before its first test and ran to completion under
    # `setarch -R`; and in CI, where one start was asked and started, one
    # program of 205 then died so and wrote no report (w3c_cpp_185 on
    # 2026-12-19, w3c_cpp_554 on 2026-12-20). So one start that succeeds says
    # nothing of the next, and the gate does not ask one: every program starts
    # with address randomisation off wherever the machine allows it, and so
    # starts the same way each time. A gate that starts them in an image asks
    # for the seccomp profile that allows the personality `setarch -R` sets
    # (`container_fixed_address_layout` in its entry), since Docker's default
    # refuses it; there, as on a build machine, the bits the kernel would
    # randomise (vm.mmap_rnd_bits) are never read, for with the persona set it
    # randomises nothing. Where the machine still refuses, the programs start
    # as they are only where the kernel randomises no more bits than the
    # runtime knows; elsewhere that is a fact about the machine, not about the
    # tree.
    local refused rnd_bits
    refused="$(mktemp)"
    sce_gate_on_exit "rm -f '$refused'"
    SCE_GATE_RUN_UNDER=(setarch "$(uname -m)" -R)
    if ! "${SCE_GATE_RUN_UNDER[@]}" true 2>"$refused"; then
        SCE_GATE_RUN_UNDER=()
        # The file is root's alone (mode 0600): a gate that runs as a user, as
        # it does in its image on a hosted runner, cannot read it, and its
        # refusal is said beside setarch's. Read unguarded under `set -e`, that
        # refusal ended the gate with no word on five jobs of 2026-12-20
        # (`_sce_gate_say_unchecked_end` names them).
        rnd_bits="$(cat /proc/sys/vm/mmap_rnd_bits 2>>"$refused")" || rnd_bits=""
        if [[ ! "$rnd_bits" =~ ^[0-9]+$ ]]; then
            cat "$refused" >&2
            sce_gate_cannot_run "this machine will not turn address randomisation off for ThreadSanitizer's programs (setarch -R, above), and how many bits its kernel randomises mmap with cannot be read here (vm.mmap_rnd_bits, which only root may read; above), so whether each of them starts cannot be said. Nothing is claimed about the tree; run the gate where setarch -R is allowed, or where vm.mmap_rnd_bits reads at most 28."
        elif (( rnd_bits > 28 )); then
            cat "$refused" >&2
            sce_gate_cannot_run "this kernel randomises mmap with $rnd_bits bits (vm.mmap_rnd_bits), more than ThreadSanitizer's runtime knows, so some of its programs would not start, and this machine will not turn address randomisation off for them (setarch -R, above). Nothing is claimed about the tree; run the gate where vm.mmap_rnd_bits is at most 28, or where setarch -R is allowed."
        fi
    fi
    if (( ${#SCE_GATE_RUN_UNDER[@]} )); then
        sce_gate_step "ThreadSanitizer's programs start with address randomisation off; the cases run under setarch -R"
    fi
    SCE_GATE_RUN_UNDER+=(env "$options")
    "${SCE_GATE_RUN_UNDER[@]}" "$program" --gtest_list_tests "$@" >"$list" 2>&1 || {
        cat "$list" >&2
        sce_gate_fail "$program did not list its cases"
    }
}

# ── The C++ W3C programs of one tree ──────────────────────────────────
#
# tests/w3c/W3CPrograms.cmake declares, in every tree that includes it (the
# main tree and both emscripten trees), one program per W3C test number,
# `w3c_cpp_test_<number>`, registered as the ctest `w3c_cpp_<number>`, and the
# interactive suite, registered as `ComprehensiveInteractiveTests`, all under
# the label `w3c_cpp`. `w3c-cpp` runs them in the main tree and `w3c-wasm` in
# each emscripten tree, the whole label or one shard of it
# (scripts/lib/ctest_shards.py), and both judge a run here, by one set of rules:
#
#   - every test the run selected ran (ctest's count against the selection's);
#   - each W3C program wrote its JUnit report into its own run directory
#     (`<tree>/tests/w3c_runs/<number>/`), every report lists each fixture of
#     its test number once on each engine, and a run of the whole label covers
#     every fixture of the registry (tests/w3c/scripts/w3c_reports.py
#     `collect`); the reports are joined into one, which
#     `sce_gate_judge_w3c_report` judges with the W3C programs' own status;
#   - the interactive suite, when the run holds it, passed, and its GoogleTest
#     report counts at least SCE_GATE_W3C_INTERACTIVE_FLOOR passing cases. It
#     runs every fixture of the registry (W3CTestRegistry::fixtureIds), and a
#     fixture it cannot find, load or start fails its cases, but for one its
#     manual verifier judges a refusal at load conformant (test 301), whose
#     cases pass on that refusal. Every run is the same run each time (delayed
#     sends on the scheduler's logical clock, a BasicHTTP post's event queued
#     before its send returns, through the W3C runner's own listener), so no
#     fixture is skipped, in any build: 202 fixtures, five cases each, and
#     three restore cases, 1013. The floor stands under them, and holds a
#     suite that selected fewer fixtures than its name claims.
#
# Usage: sce_gate_w3c_cpp_suite <build dir> <plan dir> <report dir> <what>
#   <plan dir>    the shard ctest_shards.py planned into, or "" for the label
#                 whole (which builds `w3c_cpp_tests`, every program of it)
#   <report dir>  where the joined report (w3c_test_results.xml), the ctest log
#                 (w3c_test_output.log) and the list of the tests run go
#   <what>        the tree and the shard, for the messages
# Fails the gate on any finding; on a pass it sets SCE_GATE_W3C_EXECUTED to the
# number of tests that ran, and SCE_GATE_W3C_CASES and SCE_GATE_W3C_SKIPPED as
# `sce_gate_judge_w3c_report` does.
SCE_GATE_W3C_INTERACTIVE_FLOOR=1000
SCE_GATE_W3C_EXECUTED=0
sce_gate_w3c_cpp_suite() {
    local dir="$1" plan="$2" report="$3" what="$4"
    local tests_file targets=() selection=() line expected
    mkdir -p "$report"
    report="$(cd "$report" && pwd)"
    tests_file="$report/w3c_cpp_tests"
    # A run that dies before it joins must not leave an earlier run's report
    # to be read as its own.
    rm -f "$report/w3c_test_results.xml" "$report/w3c_test_output.log" "$tests_file"

    if [[ -n "$plan" ]]; then
        cp "$plan/tests" "$tests_file"
        while IFS= read -r line; do
            [[ -n "$line" ]] && targets+=("$line")
        done <"$plan/targets"
        selection=(-R "$(<"$plan/run-regex")")
        local fixture_regex
        fixture_regex="$(<"$plan/fixture-regex")"
        if [[ -n "$fixture_regex" ]]; then
            selection+=(--fixture-exclude-setup "$fixture_regex")
        fi
    else
        ctest --test-dir "$dir" -N -L w3c_cpp \
            | sed -n 's/^ *Test  *#[0-9][0-9]*: *\(.*\)$/\1/p' >"$tests_file" \
            || sce_gate_fail "could not list the w3c_cpp tests of $what"
        targets=(w3c_cpp_tests)
    fi
    expected="$(grep -c . "$tests_file" || true)"

    sce_gate_step "building the ${#targets[@]} output(s) $what runs and what they are built from"
    if (( ${#targets[@]} > 0 )); then
        sce_gate_build "$dir" --target "${targets[@]}" \
            || sce_gate_fail "build of $what"
    fi

    # Each test writes into its own run directory, which the configure made;
    # what an earlier run left there is cleared, and the directories kept.
    local runs="$dir/tests/w3c_runs"
    if [[ -d "$runs" ]]; then
        find "$runs" -mindepth 2 -delete
    fi

    local log="$report/w3c_test_output.log" status=0
    sce_gate_step "running the $expected test(s) of $what (Interpreter + AOT, and the interactive suite)"
    # The runner logs at the level SPDLOG_LEVEL names, off unless the caller
    # asks (the lane asks for its log-level input); a failing test's output is
    # in the log either way.
    # Through `sce_gate_tested`, so a red run ends with the one test number to
    # rerun (its program built alone, `ctest -R '^w3c_cpp_<n>$'`).
    # Under what the gate starts its tests under (SCE_GATE_RUN_UNDER, empty
    # but for ThreadSanitizer's programs), which ctest and every program it
    # starts inherit. Of a red run each test that failed is shown there, with
    # ctest's summary, before anything below judges the reports: a program that
    # died wrote none, and only what it printed says of what.
    sce_gate_tested --quiet --log "$log" -- ${SCE_GATE_RUN_UNDER[@]+"${SCE_GATE_RUN_UNDER[@]}"} \
        env SPDLOG_LEVEL="${SPDLOG_LEVEL:-off}" \
        ctest --test-dir "$dir" -L w3c_cpp ${selection[@]+"${selection[@]}"} \
              --output-on-failure --no-tests=error -j "$(sce_build_jobs)" \
        || status=$?
    local executed
    executed="$(grep -oE 'out of [0-9]+' "$log" | tail -1 | grep -oE '[0-9]+' || true)"
    SCE_GATE_W3C_EXECUTED="${executed:-0}"

    # Which tests failed, by ctest's own list, so a W3C program's failure is
    # judged with its report and the interactive suite's with its own.
    local failed=() name w3c_status=0 interactive_failed=0 others=()
    while IFS= read -r line; do
        [[ -n "$line" ]] && failed+=("$line")
    done < <(sed -n '/The following tests FAILED:/,$s/^[[:space:]]*[0-9][0-9]* - \([^ ]*\) .*$/\1/p' "$log")
    for name in ${failed[@]+"${failed[@]}"}; do
        case "$name" in
            w3c_cpp_[0-9]*) w3c_status=1 ;;
            ComprehensiveInteractiveTests) interactive_failed=1 ;;
            *) others+=("$name") ;;
        esac
    done

    # Where no test failed, what ctest said last tells why the run is short.
    if (( SCE_GATE_W3C_EXECUTED != expected )); then
        (( ${#failed[@]} > 0 )) || tail -n 30 "$log" >&2
        sce_gate_fail "ran $SCE_GATE_W3C_EXECUTED of the $expected test(s) of $what (full log: $log)"
    fi

    # The whole label, unplanned or planned as one shard, is held to every
    # fixture of the registry.
    local cases collect_status=0 whole=()
    if [[ -z "$plan" ]] || [[ "$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["count"])' "$plan/plan.json")" == 1 ]]; then
        whole=(--whole)
    fi
    cases="$(python3 tests/w3c/scripts/w3c_reports.py collect \
        --registry tests/w3c/conformance/fixtures.json --runs "$runs" \
        --tests "$tests_file" --out "$report/w3c_test_results.xml" ${whole[@]+"${whole[@]}"})" \
        || collect_status=$?
    if (( collect_status != 0 )); then
        sce_gate_fail "the W3C programs of $what did not report every fixture of their test numbers once on each engine (above; full log: $log)"
    fi
    sce_gate_judge_w3c_report "$report/w3c_test_results.xml" "$log" "$w3c_status" "${cases:-0}"

    if grep -qx ComprehensiveInteractiveTests "$tests_file"; then
        if (( interactive_failed )); then
            sce_gate_fail "the interactive suite failed in $what (full log: $log)"
        fi
        local passed
        passed="$(python3 tests/w3c/scripts/w3c_reports.py interactive \
            --xml "$runs/interactive/gtest.xml" --floor "$SCE_GATE_W3C_INTERACTIVE_FLOOR")" \
            || sce_gate_fail "the interactive suite's report in $what does not hold (above)"
        sce_gate_step "$passed interactive test(s) passed in $what"
    fi

    if (( ${#others[@]} > 0 )) || (( status != 0 && ${#failed[@]} == 0 )); then
        (( ${#failed[@]} > 0 )) || tail -n 30 "$log" >&2
        sce_gate_fail "ctest exited $status for $what${others[0]:+ (failed: ${others[*]})} (full log: $log)"
    fi
}

# Put emscripten's tools on PATH when emsdk is installed and not active.
#
# `emcc` reaches PATH through `source emsdk_env.sh`, which a lane does in the
# same step that calls its gate. A local run has no such step, so an emsdk that
# IS installed still read as absent, and the skip's own advice ("install
# emsdk") sent a developer to install what they already had. Measured
# 2026-08-21: four pushes shipped a red visualizer lane because the only
# compiler that rejects them is the one `visualizer-wasm` runs.
#
# Never fails: whether the tools are now there is the caller's question, asked
# through `sce_gate_requires_tool`, which knows whether a missing one is a skip
# or a failure.
#
# The pinned SDK is looked for too, where `scripts/install_emsdk.sh` installs
# it: EMSDK_ROOT when it is set, as a gate's image sets it for the SDK it holds,
# else the path that script derives from its release, where bx installs it as
# the `[platform.linux.tools.emsdk]` tool of bx.toml on a build machine. No
# lane step sources it for the gates.
sce_gate_activate_emsdk() {
    if ! command -v emcmake >/dev/null 2>&1; then
        local emsdk_env rev
        rev="$(sed -n 's/^EMSDK_REV="\([0-9.][0-9.]*\)"$/\1/p' "$SCE_REPO_ROOT/scripts/install_emsdk.sh" 2>/dev/null)"
        for emsdk_env in "${EMSDK:-}/emsdk_env.sh" \
            ${EMSDK_ROOT:+"${EMSDK_ROOT}/emsdk_env.sh"} \
            ${rev:+"${HOME}/.local/share/emsdk/${rev}/emsdk_env.sh"} \
            "${HOME}/emsdk/emsdk_env.sh"; do
            [ -f "${emsdk_env}" ] || continue
            # shellcheck disable=SC1090
            source "${emsdk_env}" >/dev/null 2>&1 || true
            break
        done
    fi
    sce_gate_writable_em_cache
    return 0
}

# Emscripten keeps a cache beside the compiler (`upstream/emscripten/cache`):
# the sysroot, the system libraries it builds, and files every link writes
# (the symbol lists of `tools/link.py`). An SDK installed where its account
# may not write, as a build machine's tool store holds it, therefore fails
# every link, and CMake's probes report that as a missing feature. Measured
# 2026-11-24 on the fleet: `find_package(Threads)` failed in every emscripten
# tree with "Could NOT find Threads", because its `CMAKE_HAVE_LIBC_PTHREAD`
# probe died writing `cache/symbol_lists` on a read-only file system.
#
# Emscripten's answer for such an install is `EM_CACHE`, a cache elsewhere.
# It is placed per account, per release and per what the SDK's cache holds (its
# files, by name and size), seeded once from that cache so the prebuilt sysroot
# is not built again, and the seed is renamed into place whole so two gates
# starting together never share a half-copied one. What it holds is in the
# name because a home outlives the SDK it was seeded from: a gate in an image
# keeps its home from run to run (scripts/gate), and an image whose SDK gained
# the ports of the DOOM example at the same release would have been given the
# seed without them. A cache this account can write is used as it is. One
# `emsdk_env.sh` set is not trusted for that: it exports `EM_CACHE` as the
# SDK's own directory (measured 2026-11-24, the first version of this
# function returned on any `EM_CACHE` and the fleet's links still failed).
sce_gate_writable_em_cache() {
    local emcc root sdk_cache version held dest staging
    emcc="$(command -v emcc 2>/dev/null)" || return 0
    root="$(dirname "$(readlink -f "$emcc")")"
    sdk_cache="${EM_CACHE:-$root/cache}"
    [[ -w "$sdk_cache" ]] && return 0
    version="$(tr -d '"' <"$root/emscripten-version.txt" 2>/dev/null)"
    held="$({ find "$sdk_cache" -type f -printf '%P %s\n' 2>/dev/null || true; } \
        | LC_ALL=C sort | sha256sum | cut -c 1-16)"
    dest="${XDG_CACHE_HOME:-$HOME/.cache}/sce-emscripten/${version:-unknown}-$held"
    if [[ ! -d "$dest" ]]; then
        mkdir -p "$(dirname "$dest")" || return 0
        staging="$(mktemp -d "$(dirname "$dest")/.seed.XXXXXX")" || return 0
        if [[ -d "$sdk_cache" ]]; then
            cp -a "$sdk_cache/." "$staging/" 2>/dev/null || true
        fi
        # `cp -a` keeps the store's modes, which deny writing: the copy is
        # this account's to write, which is the whole point of it.
        chmod -R u+w "$staging" 2>/dev/null || true
        mv -T "$staging" "$dest" 2>/dev/null || rm -rf "$staging"
    fi
    # A cache an earlier version of this function seeded kept the store's
    # read-only modes (measured 2026-11-24 on the fleet, `dr-xr-xr-x`).
    if [[ ! -w "$dest" ]]; then
        chmod -R u+w "$dest" 2>/dev/null || true
    fi
    export EM_CACHE="$dest"
}

# The node an emscripten module runs on: the one the SDK names (`em-config
# NODE_JS`), which its toolchain file also hands ctest as the emulator that
# runs every test program. Not the `node` on PATH: a module is generated for
# the runtime its SDK ships, and another release runs it with other limits.
# Measured 2026-11-24: the browser Interpreter's replay of `static_union`
# passed on hosted runners, whose PATH held the SDK's node 24.19.0, and ended
# "Maximum call stack size exceeded" on every build machine, whose PATH held
# the system's node 18.19.1. Sets SCE_GATE_EMSCRIPTEN_NODE and returns 0, or
# returns 1 when no SDK is active or it names no node it ships.
sce_gate_emscripten_node() {
    sce_gate_activate_emsdk
    command -v em-config >/dev/null 2>&1 || return 1
    local named
    named="$(em-config NODE_JS 2>/dev/null)" || return 1
    # A config may hold a list (the binary and its arguments): its first word.
    named="${named//[\[\]\'\",]/ }"
    read -r named _ <<<"$named"
    [[ -n "$named" && -x "$named" ]] || return 1
    SCE_GATE_EMSCRIPTEN_NODE="$named"
}

# The two emscripten build trees, and the one configure every gate that builds
# in one of them runs.
#
# A tree has threads or it has not (SCE_WASM_THREADS in the root list), and the
# engine it builds is threaded or host-driven accordingly
# (sce/include/common/ThreadSupport.h):
#
#   build_wasm      threads: the Node programs. `cpp-suite-wasm` and
#                   `scripts/build_wasm.sh` build all of them.
#   build_wasm_web  no threads: the browser module, which `visualizer-wasm`
#                   builds and the deploy publishes, and the W3C runner and
#                   the interactive suite, which run the host-driven engine.
#
# `w3c-wasm` builds and runs the W3C runner and the interactive suite in both.
#
# Two spellings of one tree's configure would be two trees in one directory: a
# generator chosen by one gate and refused by the next ("Does not match the
# generator used previously"), or a build type that flips the whole tree from
# one gate to the other. Both are gitignored, so building in them touches no
# tracked file.
#
# Returns the configure's status; the caller names what failed.
SCE_WASM_BUILD_DIR="build_wasm"
SCE_WASM_WEB_BUILD_DIR="build_wasm_web"

# What a tree's configure needs beyond emsdk: the Rust toolchain that builds
# sce-build's ECMAScript frontend for the emscripten target
# (scripts/lib/wasm_rust.sh says which, and why the tree with threads needs a
# pinned nightly). Both trees link that frontend, so both configures ask here.
#
# The target is part of the release the runner chose, as every part of it is
# (see "The Rust a gate needs beyond the release the runner chose" below), and
# is never added here. Where the declared nightly is missing, a hosted runner
# installs it, as every gate's missing toolchain is installed there
# (`sce_gate_require_rust` below), and anywhere else the configure is refused
# with what is missing and the command for it: a build machine has every
# declared toolchain before a unit runs, and on a developer's machine
# installing a toolchain is not a side effect of a configure. It lives in the
# gate rather than in each workflow so that every lane, the pre-push gate and a
# local `scripts/build_wasm.sh` get the same answer from one place.
sce_gate_prepare_wasm_rust() {
    local threads="$1"
    # shellcheck disable=SC1091
    source "$SCE_REPO_ROOT/scripts/lib/wasm_rust.sh"
    sce_wasm_rust_present "$threads" && return 0
    if sce_wasm_rust_release_has_target && sce_rust_on_hosted_runner; then
        sce_wasm_rust_install_nightly || return 1
        sce_wasm_rust_present "$threads" && return 0
    fi
    echo "the emscripten trees build the ECMAScript frontend with Rust: $(sce_wasm_rust_missing "$threads")" >&2
    return 1
}
sce_gate_configure_wasm_build_dir() {
    local dir="$1" threads="$2"
    sce_gate_prepare_wasm_rust "$threads" || return 1
    # A kept tree remembers what its probes found (`find_package(Threads)`
    # among them) as cache entries CMake does not ask again, and those answers
    # are the compiler's and its cache's. A tree configured with another
    # compiler or another `EM_CACHE` is emptied, as a tree of another
    # generator is (`sce_gate_configure_tree`): its contents are regenerable.
    local toolchain
    toolchain="emcc=$(readlink -f "$(command -v emcc 2>/dev/null)" 2>/dev/null) em_cache=${EM_CACHE:-sdk}"
    if [[ -f "$dir/CMakeCache.txt" ]] \
            && [[ "$(head -n 1 "$dir/sce_gate_toolchain" 2>/dev/null)" != "$toolchain" ]]; then
        sce_gate_step "emptying $dir: configured with another emscripten or cache than this run's"
        find "$dir" -mindepth 1 -maxdepth 1 ! -name CACHEDIR.TAG -exec rm -rf {} +
    fi
    sce_gate_build_cache "$dir" || return 1
    local GENERATOR=()
    command -v ninja >/dev/null 2>&1 && GENERATOR=(-G Ninja)
    # The generator this tree's configure asks for its plans, resolved as
    # every in-tree consumer resolves it (`sce_gate_codegen`) and named, not
    # left to the configure's own search: that search found a release binary
    # an earlier build had left in `target/`, built from other sources, the
    # first time a tree was configured from nothing (2026-11-24).
    local codegen
    codegen="$(sce_gate_codegen)" || return 1
    _sce_gate_tree_register "$dir" emcmake cmake -S . -B "$dir" -DCMAKE_BUILD_TYPE=Release \
        -DSCE_WASM_THREADS="$threads" -DSCE_CODEGEN="$codegen" "${SCE_GATE_GENERATED_CXX[@]}" \
        ${GENERATOR+"${GENERATOR[@]}"} -Wno-dev
    emcmake cmake -S . -B "$dir" -DCMAKE_BUILD_TYPE=Release \
        -DSCE_WASM_THREADS="$threads" -DSCE_CODEGEN="$codegen" "${SCE_GATE_GENERATED_CXX[@]}" \
        ${GENERATOR+"${GENERATOR[@]}"} -Wno-dev >/dev/null || return 1
    printf '%s\n' "$toolchain" >"$dir/sce_gate_toolchain"
}
sce_gate_configure_wasm_tree() {
    sce_gate_configure_wasm_build_dir "$SCE_WASM_BUILD_DIR" ON
}
sce_gate_configure_wasm_web_tree() {
    sce_gate_configure_wasm_build_dir "$SCE_WASM_WEB_BUILD_DIR" OFF
}

# ── The Rust a gate needs beyond the release the runner chose ──
#
# The runner puts the Rust release on PATH (`scripts/gate`, "The Rust release
# the gates run on"). A gate that needs another toolchain (the pinned nightly,
# the release a package names as its `rust-version`), or a target or component
# of the release, asks here.
#
# A TOOLCHAIN is where its declaration puts it, ~/.local/rust/<toolchain>
# (scripts/lib/rust_toolchains.sh): every toolchain a gate uses is a
# `[platform.linux.tools.rust*]` table of bx.toml, and a build machine has each
# one before a unit that needs it is placed there. A TARGET or COMPONENT of the
# release is part of that release's declaration. So a gate installs nothing on
# a build machine, where units run side by side in one account and rustup run
# concurrently in one home left a toolchain half installed (2026-10-20).
#
# A hosted runner is one job in one account, and its toolchain is the lane's
# own setup. A TOOLCHAIN that is missing is installed there by its declared
# install (`scripts/install_rust.sh --declared`, into ~/.local/rust/ with a
# rustup home of its own). A TARGET or COMPONENT is never added by a gate: the
# lane installs the release with every part its declaration lists
# (.github/actions/install-rust reads the install line of
# `[platform.linux.tools.rust]`), and a gate in an image (docs/adr/0145) runs
# on that release mounted read-only with no rustup beside it, where the
# `rustup target add` these functions ran ended the emscripten gates with
# "command not found". Anywhere a missing one ends the gate with 3, "could not
# run", naming what installs it: what is missing is the machine's, not the
# tree's.

# Sets SCE_GATE_RUST_BIN to the `bin/` of declared toolchain `$1` (`1.87.0`,
# `nightly-2026-10-08`), for a command that runs on it:
#   PATH="$SCE_GATE_RUST_BIN:$PATH" cargo ...
# Called directly, never in `$(...)`: it ends the gate when the toolchain is
# absent, and an exit in a subshell would end only the subshell.
SCE_GATE_RUST_BIN=""
sce_gate_require_rust() {
    local toolchain="$1"
    # Sourced here for the reason `sce_build_jobs` sources its library inside the
    # function: a gate that never asks must not need the file.
    # shellcheck disable=SC1091
    source "$SCE_REPO_ROOT/scripts/lib/rust_toolchains.sh"
    if ! SCE_GATE_RUST_BIN="$(sce_rust_toolchain_bin "$toolchain")" && sce_rust_on_hosted_runner; then
        sce_gate_step "Rust $toolchain: installing the declared toolchain on this hosted runner"
        bash "$SCE_REPO_ROOT/scripts/install_rust.sh" --declared "$toolchain" >&2 \
            || sce_gate_fail "scripts/install_rust.sh --declared $toolchain did not install it"
        SCE_GATE_RUST_BIN="$(sce_rust_toolchain_bin "$toolchain")" || SCE_GATE_RUST_BIN=""
    fi
    [[ -n "$SCE_GATE_RUST_BIN" ]] \
        || sce_gate_cannot_run "Rust $toolchain is not installed at $(sce_rust_toolchain_dir "$toolchain"). A build machine gets it from bx.toml (bx-provision <alias> --apply installs every [platform.linux.tools.rust*] table); anywhere else: scripts/install_rust.sh --declared $toolchain"
    sce_gate_step "Rust $toolchain from $(sce_rust_toolchain_dir "$toolchain")"
}

# Whether the Rust on PATH has the standard library of target `$1`. Asked of
# the compiler, not of rustup: the release the runner chose may be no rustup's.
sce_gate_rust_has_target() {
    [[ -d "$(rustc --print target-libdir --target "$1" 2>/dev/null)" ]]
}

# The Rust on PATH has target `$1`, or the gate ends. A machine that has a
# compiler and not the target fails inside cargo with "can't find crate for
# `core`", which reads as a fault in the tree.
sce_gate_require_rust_target() {
    local target="$1"
    sce_gate_rust_has_target "$target" && return 0
    sce_gate_cannot_run "the $target standard library is not part of $(rustc --version 2>/dev/null || echo 'the Rust on PATH'). The pinned release carries it ([platform.linux.tools.rust] of bx.toml): a build machine gets it from bx-provision <alias> --apply, a hosted lane from .github/actions/install-rust, anywhere else from scripts/install_rust.sh --declared <the SCE_RUST_RELEASE of scripts/lib/rust_toolchains.sh>"
}

# A Windows host's vcpkg installation of triplet `$1`, made ready for a build
# with MSVC whose build scripts link what it holds: libxml2, which the
# generator links (sce-build's `xsd` feature, through the `libxml` crate,
# which finds the port through vcpkg and generates its bindings with libclang),
# and what a gate installs beside it. VCPKG_ROOT is made a Windows path,
# SCE_VCPKG_PREFIX names the triplet's tree, its DLLs are put on PATH for the
# programs that load them (a build script, the generator, a test), the `vcpkg`
# crate is told to link them as DLLs, and LIBCLANG_PATH defaults to the LLVM
# Visual Studio carries. Run in Git Bash; a part that is missing ends the gate
# as "could not run".
sce_gate_msvc_vcpkg() {
    local triplet="$1" vswhere vs_install
    [[ -n "${VCPKG_ROOT:-}" && -d "${VCPKG_ROOT}" ]] ||
        sce_gate_cannot_run "VCPKG_ROOT names no vcpkg checkout (got '${VCPKG_ROOT:-}')"
    VCPKG_ROOT="$(cygpath -m "$VCPKG_ROOT")"
    export VCPKG_ROOT
    SCE_VCPKG_PREFIX="$VCPKG_ROOT/installed/$triplet"
    [[ -d "$SCE_VCPKG_PREFIX" ]] ||
        sce_gate_cannot_run "vcpkg under $VCPKG_ROOT has installed nothing for $triplet"
    PATH="$(cygpath -u "$SCE_VCPKG_PREFIX/bin"):$PATH"
    export PATH
    export VCPKGRS_DYNAMIC=1
    if [[ -z "${LIBCLANG_PATH:-}" ]]; then
        vswhere="$(cygpath -u "${ProgramFiles:-C:\\Program Files} (x86)")/Microsoft Visual Studio/Installer/vswhere.exe"
        [[ -x "$vswhere" ]] || sce_gate_cannot_run "LIBCLANG_PATH is unset and there is no vswhere at $vswhere"
        vs_install="$("$vswhere" -latest -products '*' -property installationPath | tr -d '\r')"
        LIBCLANG_PATH="$(cygpath -m "$vs_install")/VC/Tools/Llvm/x64/bin"
    fi
    [[ -f "$(cygpath -u "$LIBCLANG_PATH")/libclang.dll" ]] ||
        sce_gate_cannot_run "no libclang.dll in LIBCLANG_PATH ($LIBCLANG_PATH): install Visual Studio's C++ Clang tools"
    export LIBCLANG_PATH
}

# The path of LLVM tool `$1` (`llvm-size`, `llvm-objdump`) that ships in the
# `llvm-tools` component of the Rust on PATH, or nothing when that toolchain
# has no such component. The pinned release carries it on a build machine and
# in a hosted lane alike (`[platform.linux.tools.rust]` of bx.toml).
sce_gate_rust_llvm_tool() {
    local candidate
    candidate="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/$1"
    [[ -x "$candidate" ]] && printf '%s\n' "$candidate"
}

# Remove ctest log temporaries that interrupted runs left behind.
#
# ctest writes `Testing/Temporary/LastTest.log.tmpNNNNN` while a suite runs and
# renames it to `LastTest.log` when the suite finishes. So every `.tmp` file
# still present belongs to a run that was killed — a Ctrl-C, a timeout, a
# machine that went down — and nothing in this tree ever removed one.
#
# Measured 2026-08-12: 40 orphans totalling 774 MB in `build/Testing`, all from
# a single day in April, one of them 652 MB on its own. A completed run's log
# is 1 MB; the 652 MB one had been running at spdlog debug level. The size is
# incidental — the unbounded part is that the count only ever goes up.
#
# Age, not mere existence: a suite running right now owns a fresh `.tmp`, and
# deleting that would corrupt a concurrent gate's log. The threshold is far
# longer than any suite here (the longest measured is 437s), so a live run is
# never a candidate.
sce_prune_ctest_temporaries() {
    local dir="$1/Testing/Temporary"
    [[ -d "$dir" ]] || return 0
    local pruned
    pruned="$(find "$dir" -maxdepth 1 -name 'LastTest.log.tmp*' -mmin +60 -print -delete 2>/dev/null | wc -l)"
    if (( pruned > 0 )); then
        sce_gate_step "pruned $pruned ctest log(s) left by interrupted runs"
    fi
    return 0
}

# Resolve a tool the gate needs, or decide honestly what its absence
# means.
#
# Two callers want opposite things from a missing toolchain. A developer
# on a machine without clang wants the rest of the suite to keep
# running; a CI lane named for a check wants that check to have actually
# run before it reports green. The switch between them is
# `SCE_REQUIRE_TOOLS`, which is the same variable
# `sce-build/crates/toolchain/src/toolchain.rs` uses on the Rust side, so both
# halves of the harness answer to one setting.
#
# Without it: skip the rest of the gate (`sce_gate_skip`). With it: fail,
# naming the package that supplies the binary.
#
# `sce_gate_requires_tool` is the marker `hook_ci_parity.rs` scans for.
# The pairing it enforces — a lane that runs a skip-capable gate must
# set the variable and install the package — is what makes "CI installs
# it" a checked claim rather than a comment. The comment was already
# there, above the clang-19 install in `embed-vendor-smoke.yml`, saying
# an uninstalled toolchain "would turn this job green without running
# the assertion it exists for". Nothing acted on it.
#
# It returns with the tool there and ends the gate without it, so a call site is
# the call alone:
#   sce_gate_requires_tool clang++-19 clang-19
# Until 2026-12-24 it returned 1 for a skip and each caller wrote its own
# `|| exit 0` or `|| return 0`, a second way out of a gate beside
# `sce_gate_skip`.
sce_gate_requires_tool() {
    local bin="$1" package="$2"
    if command -v "$bin" >/dev/null 2>&1; then
        return 0
    fi
    # A landing counts no skip as a pass, and a missing tool is the machine's
    # fault, not the tree's: 3, from the skip, whatever SCE_REQUIRE_TOOLS says.
    if ! sce_gate_landing; then
        case "${SCE_REQUIRE_TOOLS:-}" in
            "" | 0 | false) ;;
            *) sce_gate_fail "${bin} not on PATH and SCE_REQUIRE_TOOLS is set — install ${package}. A lane that sets this variable is claiming the check ran." ;;
        esac
    fi
    sce_gate_skip "${bin} is not on PATH (install ${package}, or set SCE_REQUIRE_TOOLS=1 to make this a failure)."
}

# The major version a JDK home reports. `$1` empty means the `java` on PATH.
#
# Java 8 spells itself `1.8.0_x` and everything since spells `<major>.x`, so the
# leading `1.` is dropped before the first component is read.
sce_java_major() {
    local home="${1:-}" out version
    out="$("${home:+$home/bin/}java" -version 2>&1)" || return 1
    out="${out%%$'\n'*}"
    version="${out#*\"}"
    version="${version%%\"*}"
    case "$version" in
    1.*) version="${version#1.}" ;;
    esac
    printf '%s' "${version%%.*}"
}

# ── The JDK Gradle will ACTUALLY run on ───────────────────────────
#
# TWO gates drive Gradle — `w3c-kotlin` and `ecma262-lowered-kotlin` — and both
# need the same guarantee, so it is written once. A second copy would be a
# second answer to "which JVM is this", free to fall behind the first exactly
# when a machine's `JAVA_HOME` is the problem.
#
# "Is there a java" and "which java does Gradle use" are different questions:
# Gradle honours `JAVA_HOME` over the `java` on PATH, and nothing keeps the two
# in step.
#
# Measured 2026-08-24 on a build machine whose `/etc/environment` carried
# `JAVA_HOME=…java-8-openjdk…` for an unrelated toolchain: `java --version` said
# 17, `update-alternatives` said 17, and Gradle compiled the build scripts on 8
# — failing on a `ByteArrayOutputStream.toString(Charset)` overload that Java 10
# added. Nothing in that error named a JDK, and the gate had no way to say "you
# are on the wrong one".
#
# So the floor is READ from a file that pins it, and this makes the same
# guarantee wherever the gate runs rather than inheriting whatever the machine
# happens to export. Two files pin one: a Gradle build's `jvmToolchain(N)`, the
# Java toolchain its modules compile and run their tests on, which is what a gate
# that runs in an image names (the image's JDK is the one on its PATH, and the
# build's toolchain is what that JDK has to satisfy); and a workflow's
# `java-version:`, which `actions/setup-java` installs on a lane that is not in
# an image yet.
#
# An adequate `JAVA_HOME` is left alone — overriding a deliberate choice is not
# a gate's business. `SCE_JAVA_HOME` names one explicitly for a layout the
# search below does not know.
#
# `$1` is the Gradle build whose `jvmToolchain(N)`, or the workflow whose
# `java-version:`, is the floor.
sce_gate_require_jdk() {
    local pin_file="$1" floor now candidate

    # Deliberately not skip-capable. A lane obtains its JDK from the image its
    # gate runs in or through `actions/setup-java`, and these gates are
    # selected only when the Kotlin backend changed — a skip there would be
    # silence about the exact change that asked for the check.
    command -v java >/dev/null 2>&1 \
        || sce_gate_fail "java is not on PATH, and this gate was selected because the Kotlin backend changed. Install a JDK 17+ (apt install openjdk-17-jdk) — skipping here would report green on an unverified backend."

    floor="$(sed -n \
        -e "s/^[[:space:]]*java-version:[[:space:]]*['\"]\{0,1\}\([0-9]\{1,\}\).*/\1/p" \
        -e "s/^[[:space:]]*jvmToolchain(\([0-9]\{1,\}\)).*/\1/p" \
        "$pin_file")"
    floor="${floor%%$'\n'*}"
    [ -n "$floor" ] \
        || sce_gate_fail "no \`jvmToolchain(N)\` or \`java-version:\` pin found in $pin_file — this gate derives its JDK floor from the toolchain the build declares, and a missing pin would let it run on any JVM."

    if [ -z "${JAVA_HOME:-}" ] || [ "$(sce_java_major "${JAVA_HOME:-}" || echo 0)" -lt "$floor" ]; then
        # The pinned major first, then anything at or above the floor: a
        # machine that carries several JDKs should land on the one CI uses,
        # not merely on one that compiles.
        for candidate in ${SCE_JAVA_HOME:+"$SCE_JAVA_HOME"} \
            "/usr/lib/jvm/java-$floor-openjdk-"* /usr/lib/jvm/java-*-openjdk-*; do
            # `javac`, not `java`: a JRE runs the tests but cannot compile
            # them, and one of the fleet's "JDK 21" directories turned out to
            # be exactly that — a JRE whose `bin/` holds four files and no
            # compiler.
            [ -x "$candidate/bin/javac" ] || continue
            [ "$(sce_java_major "$candidate" || echo 0)" -ge "$floor" ] || continue
            export JAVA_HOME="$candidate"
            break
        done
    fi

    now="$(sce_java_major "${JAVA_HOME:-}" || echo 0)"
    [ "$now" -ge "$floor" ] \
        || sce_gate_fail "Gradle would run on JDK $now, and this suite needs $floor+ (the version ${pin_file##*/} installs). JAVA_HOME=${JAVA_HOME:-<unset>}. Install a JDK $floor, or point SCE_JAVA_HOME at one — running on an older JVM fails inside a build script with a message that names no JDK."
    sce_gate_step "Gradle will run on JDK $now (floor $floor from ${pin_file##*/})"
}

# ── Gradle, with nothing of it left running when it returns ─────────
#
# Every gate that drives Gradle once per run passes these, so that the build's JVMs
# end with the build. `gradle.properties` asks for a daemon
# (`org.gradle.daemon=true`), which a developer's repeated builds reuse, and a
# Kotlin compile starts a compile daemon of its own. A gate is one run: neither
# is reused by it, and both outlive it.
#
# ⚠ What outlives a gate is not harmless. bx runs a unit whose reads it records
# under `strace -f` (docs/rfc/0084 in the bx repository), and `strace -f`
# ends only when every process it follows has ended, a daemon included. Measured
# 2026-11-26 on land item 437: `ecma262-lowered-kotlin` printed
# "gate: 2 gate(s) passed." and its unit then ran on for 30 minutes, `strace`
# waiting on the Gradle daemon the gate had left (its threads "Daemon health
# stats", "Daemon periodic"), until the unit's idle limit ended it and the
# landing was returned as not measured. The same build under `strace -f` on a
# build machine did not end in 30 minutes either.
#
# So the build runs without a daemon to come back to: `--no-daemon` runs it in
# a JVM that ends when the build does (a single-use one where the declared
# `org.gradle.jvmargs` need it), and the Kotlin compile runs inside that JVM
# (`kotlin.compiler.execution.strategy=in-process`) rather than in a compile
# daemon. `w3c-kotlin` does not use this: its rows share one Gradle daemon and
# one compile daemon on purpose, and it measures both heaps
# (`scripts/gates/w3c-kotlin.sh` says why).
#
# An array, expanded right after `./gradlew`, rather than a function around it:
# a call keeps `./gradlew` as the word that starts it, which is how
# `scripts/lib/repro.py` knows the runner and `hook_ci_parity` reads its tasks,
# and a call through `env` still runs it.
SCE_GATE_GRADLE_ONE_RUN=(--no-daemon -Pkotlin.compiler.execution.strategy=in-process)

# ── The Swift toolchain the Swift packages will ACTUALLY be built with ──
#
# The Swift gate needs the same guarantee the JDK one makes, and for the same
# reason: "is there a `swift`" and "which toolchain builds the package" are
# different questions. A toolchain is installed by hand under
# `~/.local/share/swift/<version>/` (`[platform.linux.tools.swift]` in `bx.toml`) and is not on
# PATH, and a machine that carries an older `swift` on PATH would build the
# packages with a compiler this repository never ran them on: the Swift
# Testing library and the language mode both moved between releases.
#
# The version is READ from `bx.toml` (`scripts/lib/swift_pin.sh`): what `provision`
# installs on a build machine, what `scripts/install_swift_toolchain.sh` installs
# elsewhere, and what the swift image the Swift gates run in installs
# (tools/ci-images/swift/Containerfile, which names the release and its checksum
# itself, ADR 0145). This check is what holds the image to the pin: a `swift` of
# another release ends the gate, so the two cannot disagree without a red that
# names both.
#
# Exact, not a floor: unlike a JDK, a Swift release is a different compiler,
# and the packages are verified on one. A toolchain of another version is not
# used even when it is the one on PATH.
#
# Deliberately not skip-capable, for the reason `sce_gate_require_jdk` states:
# the gate is selected because the Swift backend changed, and a skip would be
# silence about that change.
#
sce_gate_require_swift() {
    local version tag link

    source "$SCE_REPO_ROOT/scripts/lib/swift_pin.sh"
    version="$(sce_swift_pin_version)"
    [ -n "$version" ] \
        || sce_gate_fail "no \`[platform.linux.tools.swift]\` version found in bx.toml — this gate takes its toolchain from the pin the build machines install, and a missing pin would let it build on any Swift."

    # What `swift --version` prints in parentheses: `swift-6.4-RELEASE` for the
    # release `6.4.0`, and `swift-6.4.1-RELEASE` for a patch release.
    tag="$(sce_swift_pin_tag "$version")"

    if ! { command -v swift >/dev/null 2>&1 && grep -qF "$tag" <<<"$(swift --version 2>&1)"; }; then
        link="$HOME/.local/share/swift/$version/bin/swift"
        if [ -x "$link" ]; then
            # `swiftc` and the rest of the toolchain sit beside the file the
            # link points to, not beside the link.
            PATH="$(dirname "$(readlink -f "$link")"):$PATH"
            export PATH
        fi
    fi

    command -v swift >/dev/null 2>&1 \
        || sce_gate_fail "swift is not on PATH and $HOME/.local/share/swift/$version/bin/swift does not exist, and this gate was selected because the Swift backend changed. Install Swift $version (\`provision <alias>\` installs the \`[platform.linux.tools.swift]\` pin of bx.toml) — skipping here would report green on an unverified backend."
    grep -qF "$tag" <<<"$(swift --version 2>&1)" \
        || sce_gate_fail "swift would build the packages with $(swift --version 2>&1 | sed -n 1p), and they are verified on $tag (the \`[platform.linux.tools.swift]\` pin of bx.toml). Install Swift $version under ~/.local/share/swift/$version/ with scripts/install_swift_toolchain.sh — another release is a different compiler."
    sce_gate_step "Swift $tag (pinned by bx.toml)"
}

# ── The rev-pinned validator, in an image ──
#
# Suites that drive the staged citation stage (`gate_registry_contract` among
# them) need the rev-pinned `mnemosyne-cli`, which the stage resolves under
# `$HOME/.local/share/mnemosyne-rev/<rev>` and refuses without (exit 3, "the gate
# could not run"). A machine's home has it from bx.toml
# (`[platform.linux.tools.mnemosyne-cli]`). A gate in an image runs with the
# image's own home, kept across runs and empty on the first (`gate_in_container`
# in scripts/gate), so there the gate installs it, with the installer that is the
# one spelling of the revision and its root. A binary built on the machine is not
# handed in: it links against the machine's libc and not the image's.
#
# Idempotent: a home that carries the revision is left alone, so a lane that
# keeps the image's home across runs pays the build once per revision.
sce_gate_provide_mnemosyne_pin() {
    [[ -n "${SCE_GATE_CONTAINER:-}" ]] || return 0
    sce_gate_step "the rev-pinned mnemosyne-cli in the image's home"
    bash scripts/install_mnemosyne_cli.sh >&2 \
        || sce_gate_cannot_run "scripts/install_mnemosyne_cli.sh could not put the rev-pinned mnemosyne-cli in the image's home, and the citation suites refuse without it"
}

# ── The Python the Python suites run in ──
#
# The AOT runtime imports `lupa.lua54`, which lupa ships from 2.0 on, and a
# distribution's python3-lupa is older: the build machines carried Ubuntu's
# 1.14.1 (measured 2026-11-08). Under the system python3 every test that imports
# the runtime failed at collection, after a precondition that asked only for
# `import lupa` had passed, so the red blamed the code for a property of the
# machine.
#
# So the suites run on the repository's own environment where there is one:
# `scripts/install_sce_python.sh` builds it at
# ~/.local/share/sce-python/<revision>/, and the build machines get it as the
# `[platform.linux.tools.sce-python]` tool of bx.toml (`bx-provision <alias>
# --apply`), whose `needed_by` keeps a machine without it from taking these
# gates. Where it is absent (a developer's machine, a hosted runner that
# installed its packages with pip) the suites run on `python3`, and the
# preconditions below decide whether that Python can answer.
#
# Sets SCE_GATE_PYTHON. The revision is read from the install script, the one
# place it is written, as `genmc-queue` reads GENMC_REV from its installer.
sce_gate_python() {
    local rev tool
    rev="$(sed -n 's/^SCE_PYTHON_REV="\([0-9][0-9]*\)"$/\1/p' "$SCE_REPO_ROOT/scripts/install_sce_python.sh")"
    [ -n "$rev" ] \
        || sce_gate_fail "no SCE_PYTHON_REV line in scripts/install_sce_python.sh — the gates find the repository's Python environment by that revision"
    tool="$HOME/.local/share/sce-python/$rev/bin/python"
    if [ -x "$tool" ]; then
        SCE_GATE_PYTHON="$tool"
    else
        SCE_GATE_PYTHON=python3
    fi
    sce_gate_step "the Python suites run on $SCE_GATE_PYTHON ($("$SCE_GATE_PYTHON" --version 2>&1))"
}

# What to do about a SCE_GATE_PYTHON that cannot answer, said once for every
# precondition below. The repository's environment is bx's to keep on a build
# machine and is read-only there, so installing into it is not the remedy.
sce_gate_python_remedy() {
    if [ "$SCE_GATE_PYTHON" = python3 ]; then
        printf '%s' "Build the repository's Python environment with scripts/install_sce_python.sh (a build machine gets it as the sce-python tool of bx.toml: bx-provision <alias> --apply), or install the packages for python3 with pip."
    else
        printf '%s' "That is the repository's Python environment, built before what it should hold changed: raise SCE_PYTHON_REV in scripts/install_sce_python.sh and build it again (bx-provision <alias> --apply on a build machine, scripts/install_sce_python.sh anywhere else)."
    fi
}

# The modules `$2`... importable by SCE_GATE_PYTHON, or the gate fails naming
# them; `$1` is what needs them.
sce_gate_python_requires() {
    local who="$1" modules
    shift
    modules="$(IFS=,; printf '%s' "$*")"
    modules="${modules//,/, }"
    "$SCE_GATE_PYTHON" -c "import $modules" 2>/dev/null \
        || sce_gate_fail "$who needs the Python modules $modules, and $SCE_GATE_PYTHON cannot import them. $(sce_gate_python_remedy)"
}

# The runtime's Lua binding, at the floor `backends/python/runtime/pyproject.toml`
# pins and with the Lua 5.4 module the runtime imports. The floor is read, not
# restated, so the precondition moves with the pin, and an environment built
# before the floor was raised fails here by name rather than in the tests. `$1`
# is what needs it.
sce_gate_python_requires_lupa() {
    local who="$1" floor have
    floor="$(sed -n 's/^[[:space:]]*"lupa>=\([0-9][0-9.]*\)".*/\1/p' "$SCE_REPO_ROOT/backends/python/runtime/pyproject.toml")"
    floor="${floor%%$'\n'*}"
    [ -n "$floor" ] \
        || sce_gate_fail "backends/python/runtime/pyproject.toml declares no \"lupa>=<version>\" dependency — the precondition takes lupa's floor from the runtime's own declaration"
    have="$("$SCE_GATE_PYTHON" -c 'import importlib.metadata, lupa.lua54; print(importlib.metadata.version("lupa"))' 2>/dev/null)" \
        || sce_gate_fail "$who runs the Python runtime, which needs lupa>=$floor with its Lua 5.4 module (lupa.lua54), and $SCE_GATE_PYTHON cannot import it: a distribution's python3-lupa 1.x has no lupa.lua54. $(sce_gate_python_remedy)"
    "$SCE_GATE_PYTHON" -c 'import re, sys; key = lambda v: [int(p) for p in re.findall(r"[0-9]+", v)]; sys.exit(0 if key(sys.argv[1]) >= key(sys.argv[2]) else 1)' "$have" "$floor" \
        || sce_gate_fail "$who runs the Python runtime, which needs lupa>=$floor (backends/python/runtime/pyproject.toml), and $SCE_GATE_PYTHON has lupa $have. $(sce_gate_python_remedy)"
    sce_gate_step "lupa $have (floor $floor, from backends/python/runtime/pyproject.toml)"
}
