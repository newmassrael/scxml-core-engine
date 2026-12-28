#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: bazel-trees.yml
#
# The criterion of docs/adr/0237, step (b), judged rather than run by hand: the
# module of this repository (MODULE.bazel) builds the generator from the
# BUILD.bazel files beside its crates' manifests, runs one action per
# generation of each tree it declares (tools/bazel/sce_tree.bzl, the trees of
# tools/bazel/trees), and holds every file an action writes to the committed
# one with a diff_test. The test suite below is those holdings, every committed
# tree the root package declares. A tree no checkout commits is held to nothing
# here and is built: a file its action does not write as declared ends the build,
# and so does a document a tree materialized whole refuses or is not given.
#
# First of all, that the crates the module builds are the ones Cargo.lock holds: Bazel
# reads what crate_universe resolved of that lock, which the repository commits
# (cargo-bazel-lock.json; docs/adr/0237, D6), and crate_universe holds the file to its
# inputs by a digest. The file is written with no Bazel (scripts/regen_bazel_crates.sh),
# so this is also where the settings that script gives crate_universe's program are held
# to the ones Bazel gives it. A stale one is said to be stale here, with what writes it
# again, since crate_universe's own words name neither.
#
# Then the module as another repository takes it (docs/adr/0238, D5 and order step 5):
# scripts/smoke_bazel_consumer.sh rust, a consumer of its own whose build takes this
# checkout as its module and runs a generated machine over the body of a seam. It is
# judged here because what it builds first is the generator, so what starts this gate
# is what can break it. It builds the generator once more: under another module's build
# each file of this one has another path, and Bazel keeps none of the first build.
#
# Bazel is the pinned release (`SCE_BAZEL_VERSION` of scripts/lib/bazel_pins.sh),
# found by `sce_bazel_select`: the host image's at BAZEL_ROOT, where the gate
# runs, or the one bx installs on a build machine
# (`[platform.linux.tools.bazel]` of bx.toml). A machine with no Bazel judged
# nothing, which is "could not run" (exit 3), never a pass.
#
# It goes on past a target that does not build (`--keep_going`), so one run names
# every tree that is not given what it reads: on 2026-12-28 the first of them ended
# the run before most of the others had started. The trees and the consumer are the two
# parts of the gate ("A gate of several judgements says every one that is red",
# scripts/gates/lib.sh): neither reads what the other made, so where the lane asks for
# every failure a red tree does not hide the consumer. The lock is no part, since Bazel
# builds nothing of either from a stale one.
#
# The run leaves nothing in the checkout: no `bazel-*` links at its root
# (`--symlink_prefix=/`), and no MODULE.bazel.lock, which the repository does
# not commit (docs/adr/0237, the amendment of 2026-12-17, item 7), so the run
# neither reads nor writes one (`--lockfile_mode=off`). The Bazel server it
# starts is shut down when the gate ends.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$SCE_REPO_ROOT/scripts/lib/bazel_pins.sh"
sce_bazel_select

command -v bazel >/dev/null 2>&1 \
    || sce_gate_cannot_run "no Bazel on this machine (the host image holds the pinned one at BAZEL_ROOT; bx installs it as [platform.linux.tools.bazel] of bx.toml)"

sce_gate_on_exit "bazel shutdown >/dev/null 2>&1 || true"

# What crate_universe resolved, held to what it was resolved from. The hub is all that
# is fetched, which the build below needs in any case. A fetch that ends otherwise is
# the build's to say, which meets the same.
sce_gate_step "Bazel $SCE_BAZEL_VERSION: bazel fetch --repo=@crates (cargo-bazel-lock.json)"
resolving="$(mktemp)"
sce_gate_on_exit "rm -f '$resolving'"
bazel fetch --lockfile_mode=off --repo=@crates >"$resolving" 2>&1 || {
    cat "$resolving"
    if grep -qF "is out of date for 'sce_crates'" "$resolving"; then
        sce_gate_fail "cargo-bazel-lock.json is stale: it is not what crate_universe resolves of Cargo.lock and the manifests of MODULE.bazel. The landing queue writes it (bx.toml, [land] derive); by itself: bx --action regen-bazel-crates. Where that writes the file as it is, tools/bazel/crate_universe_inputs.py no longer writes the settings rules_rust does"
    fi
}

# The holding of each committed tree the root package declares to its
# committed files (`sce_trees` in BUILD.bazel), which gathers the trees, so that
# none is declared and not run.
BAZEL_TREE_TESTS="//:every_tree_is_the_committed_tree"

# Every tree the root package declares, a committed one and any other.
BAZEL_TREES="//:every_tree"

part_trees() {
    local status=0
    sce_gate_step "Bazel $SCE_BAZEL_VERSION: bazel test $BAZEL_TREES $BAZEL_TREE_TESTS"
    bazel test --symlink_prefix=/ --lockfile_mode=off --keep_going --test_output=errors \
        "$BAZEL_TREES" "$BAZEL_TREE_TESTS" || status=$?
    # One Bazel server at a time: the consumer's build has a server of its own.
    bazel shutdown >/dev/null 2>&1 || true

    # Bazel's exit codes: 1 a target did not build, whatever became of the tests,
    # 3 a test failed, 4 the patterns named no test. Each is the tree's failure. Any
    # other is Bazel's own (its command line, its server, its environment), which
    # judged nothing.
    case "$status" in
        0) sce_gate_step "every tree is built, and every file of a committed one is the committed file" ;;
        1) sce_gate_fail "a target of the trees did not build (Bazel's output is above, with each target and test it went on to)" ;;
        3) sce_gate_fail "an action of a tree wrote a file other than the committed one (the failing diff_test is above)" ;;
        4) sce_gate_fail "$BAZEL_TREE_TESTS names no test the module declares" ;;
        *) sce_gate_cannot_run "Bazel ended with status $status before it judged the trees (its output is above)" ;;
    esac
}

# The smoke itself goes on past a probe that is red to what Bazel has to refuse, and
# says each that did not hold.
part_consumer() {
    local status=0
    sce_gate_step "a consumer's build that takes this checkout as its module"
    bash scripts/smoke_bazel_consumer.sh rust || status=$?
    case "$status" in
        0) sce_gate_step "the consumer's machine ran over its seam's body, and Bazel refused what it may not have" ;;
        3) sce_gate_cannot_run "the consumer smoke found no Bazel to run" ;;
        *) sce_gate_fail "the consumer that takes this checkout as its module did not build or run, or was not refused what it may not have (its output is above)" ;;
    esac
}

sce_gate_parts trees consumer
