#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: doc-check.yml
#
# cargo doc with every rustdoc warning denied, over every library of the
# workspace (mirror of doc-check.yml).
#
# A broken intra-doc link is a rustdoc warning, which `RUSTDOCFLAGS=-D warnings`
# below makes an error, but only when something runs `cargo doc`. This gate used to document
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
# A library whose readers are its own developers, as the generator's crate
# sce-build is, says so in `[package.metadata.sce] document-private-items`:
# it is documented with its private items in every profile, so its docs may
# link to them (its lib.rs allows `rustdoc::private_intra_doc_links`), and
# its largest profile is all of its features, which hold every feature the
# members that depend on it ask of it.
#
# The registry maps this gate to doc-check.yml. Under the numbered stage
# table it was mapped to sce-rust-runtime-no-std.yml instead, while this
# comment already named doc-check.yml — the two workflows share the
# `backends/rust/runtime/**` trigger, so the mismatch never showed as a
# missed run except for edits to doc-check.yml itself.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# `name<US>features<US>default<US>fewest<US>private` for every workspace
# library: how many features it declares besides `default`, the ones
# `default` turns on and the fewest it builds with, each list
# comma-separated, and 1 when it is documented with its private items.
# The fields are split at the ASCII unit separator (US, 0x1f), not at a tab:
# `read` folds a run of IFS whitespace into one split, so an empty list
# between two tabs vanished and the fields after it moved one place left.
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
    sce = (package.get("metadata") or {}).get("sce") or {}
    fewest = sce.get("fewest-features", [])
    private = 1 if sce.get("document-private-items", False) else 0
    print("%s\x1f%d\x1f%s\x1f%s\x1f%d" % (package["name"], len([f for f in features if f != "default"]),
                                   ",".join(sorted(features.get("default", []))), ",".join(sorted(fewest)),
                                   private))
')" || sce_gate_fail "cargo metadata did not list the workspace"
[[ -n "$libraries" ]] || sce_gate_fail "cargo metadata listed no workspace library"

# The libraries documented with their private items leave the unified run,
# which documents public items only, and take their own largest profile.
exclude_args=()
while IFS=$'\x1f' read -r name _ _ _ private; do
    if (( private )); then
        exclude_args+=(--exclude "$name")
    fi
done <<<"$libraries"

# One library documented alone in one profile, a part of the gate.
# document_library <profile> <library> <1 with its private items, else 0>
#     [cargo option that makes the profile...]
document_library() {
    local profile="$1" name="$2" private="$3" private_args=()
    shift 3
    if (( private )); then
        private_args=(--document-private-items)
    fi
    sce_gate_step "$name alone, $profile"
    sce_gate_tested -- env RUSTDOCFLAGS="-D warnings" cargo doc -p "$name" --no-deps --lib \
        ${private_args[@]+"${private_args[@]}"} "$@" \
        || sce_gate_fail "rustdoc warnings in $name, $profile"
}

part_workspace() {
    sce_gate_step "the workspace, its features unified"
    sce_gate_tested -- env RUSTDOCFLAGS="-D warnings" cargo doc --workspace "${exclude_args[@]}" --no-deps --lib --keep-going \
        || sce_gate_fail "rustdoc warnings in the workspace, its features unified"
}

sce_gate_parts workspace
while IFS=$'\x1f' read -r name features defaults fewest private; do
    if (( private )); then
        sce_gate_part "$name, all its features" \
            document_library "all its features, with its private items" "$name" "$private" --all-features
    fi
    (( features > 0 )) || continue
    sce_gate_part "$name, its default features" \
        document_library "its default features" "$name" "$private"
    [[ "$fewest" != "$defaults" ]] || continue
    sce_gate_part "$name, the fewest features it builds with" \
        document_library "the fewest features it builds with (${fewest:-none})" "$name" "$private" \
        --no-default-features ${fewest:+--features "$fewest"}
done <<<"$libraries"
