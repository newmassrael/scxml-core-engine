#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: doc-check.yml
#
# cargo doc with every rustdoc warning denied, over every library of the
# workspace (mirror of doc-check.yml).
#
# The workspace `[lints]` deny broken intra-doc links, but that policy only
# bites when something runs `cargo doc`. This gate used to document
# sce-rust-runtime alone, and the libraries beside it rotted where nothing
# read them: measured 2026-12-04, eight more libraries failed, sce-forge-runtime
# with 93 errors. So the libraries are listed by `cargo metadata`, never by
# name here: a new library is documented the day it joins the workspace.
#
# A library is documented in each feature profile a consumer can build it in,
# because a doc link that crosses a `#[cfg]` boundary resolves in one profile
# and breaks in another (docs/adr/0053):
#
# * the workspace together, the features every member asks of the others
#   unified, which is the largest set of items any library compiles;
# * each library that declares a feature, alone with its default features,
#   and alone with the fewest it builds with, the smallest set: none (a no_std
#   runtime with no features), unless its manifest names the ones it cannot
#   go without in `[package.metadata.sce] fewest-features`.
#
# Doc links are kept profile-stable: a target that only some profiles compile
# is a plain code span, not a link.
#
# sce-build is the one library left out. It is the generator's crate, read by
# its own binaries, and its docs fail on links to its private items and on
# module docs it states twice; the files that carry most of them are being
# changed by work in flight, so its round follows that work. It is named here,
# and only here, so the exclusion is a line someone must delete.
#
# The registry maps this gate to doc-check.yml. Under the numbered stage
# table it was mapped to sce-rust-runtime-no-std.yml instead, while this
# comment already named doc-check.yml — the two workflows share the
# `backends/rust/runtime/**` trigger, so the mismatch never showed as a
# missed run except for edits to doc-check.yml itself.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

excluded=(sce-build)

# `name<TAB>features<TAB>default<TAB>fewest` for every workspace library: how
# many features it declares besides `default`, the ones `default` turns on
# and the fewest it builds with, each list comma-separated.
libraries="$(cargo metadata --no-deps --format-version 1 | python3 -I -c '
import json, sys
metadata = json.load(sys.stdin)
members = set(metadata["workspace_members"])
for package in metadata["packages"]:
    if package["id"] not in members:
        continue
    if not any("lib" in kind for target in package["targets"] for kind in target["kind"]):
        continue
    features = package["features"]
    fewest = ((package.get("metadata") or {}).get("sce") or {}).get("fewest-features", [])
    print("%s\t%d\t%s\t%s" % (package["name"], len([f for f in features if f != "default"]),
                               ",".join(sorted(features.get("default", []))), ",".join(sorted(fewest))))
')" || sce_gate_fail "cargo metadata did not list the workspace"
[[ -n "$libraries" ]] || sce_gate_fail "cargo metadata listed no workspace library"

exclude_args=()
for name in "${excluded[@]}"; do
    grep -q "^$name"$'\t' <<<"$libraries" \
        || sce_gate_fail "$name is excluded here but is no workspace library: delete it from \`excluded\`"
    exclude_args+=(--exclude "$name")
done

failed=()

sce_gate_step "the workspace, its features unified"
sce_gate_tested -- env RUSTDOCFLAGS="-D warnings" cargo doc --workspace "${exclude_args[@]}" --no-deps --lib --keep-going \
    || failed+=("the workspace, its features unified")

while IFS=$'\t' read -r name features defaults fewest; do
    (( features > 0 )) || continue
    [[ " ${excluded[*]} " == *" $name "* ]] && continue
    sce_gate_step "$name alone, its default features"
    sce_gate_tested -- env RUSTDOCFLAGS="-D warnings" cargo doc -p "$name" --no-deps --lib \
        || failed+=("$name, its default features")
    [[ "$fewest" != "$defaults" ]] || continue
    sce_gate_step "$name alone, the fewest features it builds with (${fewest:-none})"
    sce_gate_tested -- env RUSTDOCFLAGS="-D warnings" cargo doc -p "$name" --no-deps --lib --no-default-features \
        ${fewest:+--features "$fewest"} \
        || failed+=("$name, the fewest features (${fewest:-none})")
done <<<"$libraries"

(( ${#failed[@]} == 0 )) \
    || sce_gate_fail "rustdoc warnings in: $(printf '%s; ' "${failed[@]}")"
