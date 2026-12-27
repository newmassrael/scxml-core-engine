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
# inputs by a digest. A stale one is said to be stale here, with what writes it again,
# since crate_universe's own words name neither.
#
# Bazel is the pinned release (`SCE_BAZEL_VERSION` of scripts/lib/bazel_pins.sh),
# found by `sce_bazel_select`: the host image's at BAZEL_ROOT, where the gate
# runs, or the one bx installs on a build machine
# (`[platform.linux.tools.bazel]` of bx.toml). A machine with no Bazel judged
# nothing, which is "could not run" (exit 3), never a pass.
#
# It goes on past a target that does not build (`--keep_going`), so one run names
# every tree that is not given what it reads: on 2026-12-28 the first of them ended
# the run before most of the others had started.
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

# What crate_universe resolved, held to what it was resolved from. The hub is all that
# is fetched, which the build below needs in any case. A fetch that ends otherwise is
# the build's to say, which meets the same.
sce_gate_step "Bazel $SCE_BAZEL_VERSION: bazel fetch --repo=@crates (cargo-bazel-lock.json)"
resolving="$(mktemp)"
sce_gate_on_exit "rm -f '$resolving'"
bazel fetch --lockfile_mode=off --repo=@crates >"$resolving" 2>&1 || {
    cat "$resolving"
    if grep -qF "is out of date for 'sce_crates'" "$resolving"; then
        sce_gate_fail "cargo-bazel-lock.json is stale: it is not what crate_universe resolves of Cargo.lock and the manifests of MODULE.bazel. The landing queue writes it (bx.toml, [land] derive); by itself: bx --action regen-bazel-crates"
    fi
}

# The holding of each committed tree the root package declares to its
# committed files (`sce_trees` in BUILD.bazel), which gathers the trees, so that
# none is declared and not run.
BAZEL_TREE_TESTS="//:every_tree_is_the_committed_tree"

# Every tree the root package declares, a committed one and any other.
BAZEL_TREES="//:every_tree"

sce_gate_on_exit "bazel shutdown >/dev/null 2>&1 || true"

sce_gate_step "Bazel $SCE_BAZEL_VERSION: bazel test $BAZEL_TREES $BAZEL_TREE_TESTS"
status=0
bazel test --symlink_prefix=/ --lockfile_mode=off --keep_going --test_output=errors \
    "$BAZEL_TREES" "$BAZEL_TREE_TESTS" || status=$?

# Bazel's exit codes: 1 a target did not build, 3 a test failed, 4 the
# patterns named no test. Each is the tree's failure. Any other is Bazel's own
# (its command line, its server, its environment), which judged nothing.
case "$status" in
    0) sce_gate_step "every tree is built, and every file of a committed one is the committed file" ;;
    1) sce_gate_fail "a target of the trees did not build (Bazel's output is above)" ;;
    3) sce_gate_fail "an action of a tree wrote a file other than the committed one (the failing diff_test is above)" ;;
    4) sce_gate_fail "$BAZEL_TREE_TESTS names no test the module declares" ;;
    *) sce_gate_cannot_run "Bazel ended with status $status before it judged the trees (its output is above)" ;;
esac
