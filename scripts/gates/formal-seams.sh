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
# Last, a judgement whose every input is declared (docs/adr/0238, order step 3): the
# tools are the ones the repository rule of this module installs
# (`sce_seam_tools`, tools/bazel/seam_tools.bzl), fetched by the pinned Bazel the
# image holds, by the same installer and the same pins, and the test of sce-build
# that judges two bodies by them is run by its name (scripts/lib/ignored_tests.sh),
# given nothing else of this machine. Bazel's output base is under the image's home,
# so the repository is made once for each change of its pins, its rule or its
# installers.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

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
    target/debug/sce-codegen formal seams --manifest docs/formal/seams.json || status=$?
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

sce_gate_parts bodies pinned_tools
