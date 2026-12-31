#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: formal-seams.yml
#
# The bodies of the seams under Kani and CBMC, as docs/formal/seams.json declares
# them (docs/adr/0170, D4 to D6, and the amendment of order step 4): each body
# read against the condition that makes its bounded proof complete, its init and
# each operation proved by the harness written from the seam's contracts, every
# cover reached, and each change of it that breaks what a user relies on refused.
# A Rust body is proved by Kani, a C11 body by CBMC. The Rust body of a pure seam
# is also verified by Verus against the specification written from the same
# contracts, and each change of it refused by that too (docs/adr/0170, the
# amendment in order step 7).
#
# The judge is `sce-codegen formal seams` (docs/adr/0146), the command a
# consumer runs on its own manifest. Its own checks are its unit tests, which the
# Rust lanes run.
#
# Runs in the host image. The Rust releases Kani and Verus run on are the
# machine's, under ~/.local/rust, which scripts/gate mounts into the image
# (bx.toml declares them for the build machines as `rust-kani` and
# `rust-verus`; a lane installs them with `scripts/install_rust.sh
# --declared`). Kani, Verus and CBMC are fetched by `sce-codegen formal
# install` below and admitted by their digests, or found in the image's home;
# the judge itself never fetches. Without one a lane of the manifest needs, or
# where one runs out of the memory the judge gives it, the judge judged nothing
# and the gate could not run (`sce_gate_judge_ran` in lib.sh), no verdict about
# the bodies.
#
# A body whose every verdict held is kept in the discharge cache under the
# image's home and is not proved again while what it reads is the same; each
# mutant is judged on every run.
#
# Then a judgement whose every input is declared (docs/adr/0238, order step 3): the
# tools are the ones the repository rule of this module installs
# (`sce_seam_tools`, tools/bazel/seam_tools.bzl), fetched by the pinned Bazel the
# image holds, by the same installer and the same pins, and the test of sce-build
# that judges two bodies by them is run by its name (scripts/lib/ignored_tests.sh),
# given nothing else of this machine. Bazel's output base is under the image's home,
# so the repository is made once for each change of its pins, its rule or its
# installers.
#
# Last, the verdict as an action of a deployment's build (docs/adr/0238, order step
# 4): the fixture tests/seam_deployment, built by Bazel, edited as an author would and
# built again. What step 4 is accepted by is three things of those builds, and each
# is said on a line of its own, held or not, whatever became of the others; before
# them stands how many actions of the verdict each build ran, read from Bazel's
# execution log.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# In parts (docs/adr/0120, D3; docs/adr/0170, "Amended 2026-12-31"): when
# SCE_FORMAL_SEAMS_SHARD names `k/N`, as the lane's jobs do, the k-th part of the
# bodies, spread by the seconds docs/formal/seams.json weighs each with
# (`shard_units` in sce-build/crates/formal/src/formal/seams.rs, whose rule puts every
# body in one part). Every part judges the manifest's declaration whole. The two
# judgements after the bodies are of no body of the manifest, and the last part
# alone runs them: the heaviest body is the first part's, and the others are filled
# from there. Unset, every body and both.
SHARD_ARGS=()
LAST_PART=1
if [[ -n "${SCE_FORMAL_SEAMS_SHARD:-}" ]]; then
    SHARD_ARGS=(--shard "$SCE_FORMAL_SEAMS_SHARD")
    [[ "${SCE_FORMAL_SEAMS_SHARD%/*}" == "${SCE_FORMAL_SEAMS_SHARD#*/}" ]] || LAST_PART=0
fi

# `target/debug/sce-codegen` is built by `codegen-build`, which the registry
# names as this gate's dependency.
for tool in kani verus cbmc; do
    install=0
    target/debug/sce-codegen formal install --tool "$tool" || install=$?
    case "$install" in
        0) ;;
        15) sce_gate_cannot_run "the pinned $tool could not be fetched or admitted" ;;
        *) sce_gate_fail "sce-codegen formal install --tool $tool ended $install" ;;
    esac
done

part_bodies() {
    local status=0
    target/debug/sce-codegen formal seams --manifest docs/formal/seams.json \
        ${SHARD_ARGS[@]+"${SHARD_ARGS[@]}"} || status=$?
    sce_gate_judge_ran "$status" "no Kani, Verus or CBMC, or not the Rust release one runs on: scripts/install_rust.sh --declared"
    (( status == 0 )) || sce_gate_fail "a body of a seam is not as docs/formal/seams.json declares it"
}

# The judge as the action of a build runs it: told where its tools and the packages
# it builds a body from are, and given nothing else of this machine. No lock of the
# module is read or written (docs/adr/0237, the amendment of 2026-12-17, item 7).
source "$SCE_REPO_ROOT/scripts/lib/bazel_pins.sh"
source "$(dirname "${BASH_SOURCE[0]}")/../lib/ignored_tests.sh"
part_pinned_tools() {
    sce_bazel_select
    command -v bazel >/dev/null 2>&1 \
        || sce_gate_cannot_run "no Bazel on this machine (the host image holds the pinned one at BAZEL_ROOT)"
    sce_gate_on_exit "bazel shutdown >/dev/null 2>&1 || true"
    sce_gate_step "Bazel $SCE_BAZEL_VERSION: bazel fetch --repo=@sce_seam_tools"
    bazel fetch --lockfile_mode=off --repo=@sce_seam_tools \
        || sce_gate_cannot_run "the repository of the seams' tools was not made: a tool could not be fetched or admitted, or its rule is wrong (Bazel's output is above)"
    output_base="$(bazel info output_base)" \
        || sce_gate_cannot_run "Bazel did not say where its output base is"
    # Bazel keeps a repository under its canonical name, which ends with the one the
    # module gives it.
    seam_tools=("$output_base"/external/*sce_seam_tools/.local)
    [[ ${#seam_tools[@]} -eq 1 && -f "${seam_tools[0]}/pins.json" ]] \
        || sce_gate_fail "no one repository of the seams' tools under $output_base/external: ${seam_tools[*]}"
    export SCE_SEAM_TOOLS="${seam_tools[0]}"

    sce_gate_ignored_tests -p sce-build --features cli --test formal_judge -- \
        the_pinned_tools_reach_a_verdict_with_nothing_the_run_does_not_declare
}

# The actions of a verdict the build that wrote the execution log `$1` ran, one a line:
# its mnemonic (tools/bazel/seam_verdict.bzl) and its target. The log holds each action
# that ran and none whose outputs were still there.
verdict_actions() {
    python3 -I - "$1" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as log:
    text = log.read()
decoder = json.JSONDecoder()
at = 0
while True:
    while at < len(text) and text[at].isspace():
        at += 1
    if at == len(text):
        break
    spawn, at = decoder.raw_decode(text, at)
    if spawn.get("mnemonic", "").startswith("SceSeam"):
        print(spawn["mnemonic"], spawn["targetLabel"].rpartition(":")[2])
PY
}

part_deployment() {
    local work tree status ran log lost=0 flags
    sce_bazel_select
    command -v bazel >/dev/null 2>&1 \
        || sce_gate_cannot_run "no Bazel on this machine (the host image holds the pinned one at BAZEL_ROOT)"
    sce_gate_on_exit "bazel shutdown >/dev/null 2>&1 || true"
    # Not in the directory for temporary files, whose files Bazel's sandbox hides from
    # an action.
    mkdir -p target
    work="$(mktemp -d "$(cd target && pwd -P)/seam-deployment.XXXXXX")"
    sce_gate_on_exit "rm -rf '$work'"
    tree="$work/tree"
    cp -R tests/seam_deployment "$tree"
    flags=(--lockfile_mode=off --symlink_prefix=/ "--override_module=sce_seam_deployment=$tree")

    # Builds the server, the build named `$1`: `status` is Bazel's, `log` what it said,
    # and `ran` the actions of the verdict it ran, whose number is printed.
    built() {
        sce_gate_step "Bazel $SCE_BAZEL_VERSION: the deployment, $1"
        log="$work/build.log"
        status=0
        rm -f "$work/actions.json"
        bazel build "${flags[@]}" --execution_log_json_file="$work/actions.json" \
            @sce_seam_deployment//:server >"$log" 2>&1 || status=$?
        cat "$log"
        # 1 is a target that did not build. Any other is Bazel's own: its command line,
        # its server or its environment, and nothing was judged.
        (( status <= 1 )) || sce_gate_cannot_run "Bazel ended with status $status before it judged the deployment (its output is above)"
        # A build that ends before it runs anything writes no log.
        ran=""
        if [[ -f "$work/actions.json" || "$status" == 0 ]]; then
            ran="$(verdict_actions "$work/actions.json")" \
                || sce_gate_cannot_run "the execution log of the build is not read (above)"
        fi
        printf 'verdict actions, %s: %s proof(s) [%s], %s declaration(s)\n' \
            "$1" "$(run_of SceSeamProof | wc -l)" "$(run_of SceSeamProof | tr '\n' ' ')" \
            "$(run_of SceSeamDeclaration | wc -l)"
    }
    # The targets of the actions `$1` names, of those the last build ran.
    run_of() { sed -n "s/^$1 //p" <<<"$ran"; }
    # Puts `$3` in the place of `$2` in the file `$1` of the copy.
    edited() {
        local text
        text="$(<"$tree/$1")"
        [[ "$text" == *"$2"* ]] || sce_gate_fail "tests/seam_deployment/$1 holds no \"$2\", which this gate edits"
        printf '%s\n' "${text/"$2"/"$3"}" >"$tree/$1"
    }
    # Says whether the acceptance `$1` held: it did where `$2`, why it did not, is empty.
    acceptance() {
        if [[ -z "$2" ]]; then
            printf 'HELD: %s\n' "$1"
        else
            printf 'NOT HELD: %s: %s\n' "$1" "$2"
            lost=$((lost + 1))
        fi
    }

    built "first"
    (( status == 0 )) || sce_gate_fail "the deployment of tests/seam_deployment does not build, so none of its acceptances is judged (Bazel's output is above)"
    # What the counts below are read by: a build with nothing kept runs every action.
    [[ "$(run_of SceSeamProof | sort | tr '\n' ' ')" == "counter_verdict till_verdict " \
        && "$(run_of SceSeamDeclaration)" == "seams" ]] \
        || sce_gate_fail "the first build ran other actions of a verdict than a proof of each body and one judgement of the declaration: $ran"
    [[ "$(bazel run "${flags[@]}" @sce_seam_deployment//:server)" == "owed 15, change 5" ]] \
        || sce_gate_fail "the server the deployment starts does not answer what its till counts"

    local again="the same tree built again runs no action of the verdict"
    local one="an edit of one body's entry proves that body again and no other"
    local premise="a premise no assumption names fails the build, naming it"
    local broken="a body that breaks its contract fails the build of the server"
    local why

    built "again, unchanged"
    why=""
    (( status == 0 )) || why="the build failed"
    [[ -z "$ran" ]] || why="it ran $(tr '\n' ',' <<<"$ran")"
    acceptance "$again" "$why"

    edited seams.json "the display is handed the count held before, not the one given" "the display lags"
    built "after an edit of the counter's entry"
    why=""
    (( status == 0 )) || why="the build failed"
    [[ "$(run_of SceSeamProof)" == "counter_verdict" ]] || why="it proved [$(run_of SceSeamProof | tr '\n' ' ')]"
    acceptance "$one" "$why"

    cp "$tree/seams.json" "$work/seams.json"
    python3 -I -c '
import json, sys
with open(sys.argv[1], encoding="utf-8") as manifest:
    held = json.load(manifest)
del held["assumed"]
with open(sys.argv[1], "w", encoding="utf-8") as manifest:
    json.dump(held, manifest)
' "$tree/seams.json"
    built "with its assumption taken off"
    why=""
    (( status == 1 )) || why="the build held"
    grep -qF "FAIL 1 premise(s) no seam judges and no assumption names" "$log" || why="no premise is refused"
    grep -q "an unjudged premise: .*counter/counter\.c" "$log" || why="the premise is not named"
    acceptance "$premise" "$why"
    cp "$work/seams.json" "$tree/seams.json"

    edited till/src/drawer.rs "fare as u16 + fee as u16" "fare as u16"
    built "with a till that forgets the fee"
    why=""
    (( status == 1 )) || why="the build held"
    grep -qF "FAIL Drawer of documents/till.scxml: " "$log" || why="no verdict of the body is refused"
    acceptance "$broken" "$why"

    (( lost == 0 )) || sce_gate_fail "$lost of what docs/adr/0238 accepts order step 4 by did not hold (each is above)"
}

sce_gate_parts bodies
if (( LAST_PART )); then
    sce_gate_parts pinned_tools deployment
fi
