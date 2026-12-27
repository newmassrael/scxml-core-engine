#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Write cargo-bazel-lock.json, what crate_universe resolves of Cargo.lock and the
# manifests MODULE.bazel gives it (docs/adr/0237, D1 and D6; docs/adr/0238, order step
# 5). Declared as the bx action `regen-bazel-crates`, which the landing queue derives;
# run it on a build machine with `bx --action regen-bazel-crates`.
#
# NO BAZEL RUNS. What resolves is crate_universe's own program, `cargo-bazel`: Bazel
# writes it two files of settings and runs its two commands, `splice` and `generate`.
# Here tools/bazel/crate_universe_inputs.py writes the two files and this script runs the
# commands, with the arguments rules_rust gives them (crate_universe/extensions.bzl). So
# a landing asks no registry of Bazel's for its index, unpacks no rules, and fetches no
# second copy of the Rust release: cargo and rustc are the installed ones of
# rust-toolchain.toml's channel. The digest in the file names their versions and not
# their places, so the file is the one Bazel would write; the gate `bazel-trees` has
# Bazel compare it.
#
# The versions are Cargo.lock's: with `--skip-cargo-lockfile-overwrite` the program takes
# that lock as it stands and does not write it back.
#
# THE NETWORK IS ASKED FOR ONE THING, a crate Cargo.lock names that no cargo of the
# account has taken yet, by the `cargo fetch` every build of that lock begins with. The
# commands after it run with cargo offline.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"
source scripts/lib/rust_toolchains.sh

cannot_run() {
    echo "regen_bazel_crates.sh: $1" >&2
    exit 3
}

# The digest in the file names what cargo and rustc say of themselves, so another
# release here would write a file Bazel calls stale.
toolchain="$(sce_rust_toolchain_bin "$SCE_RUST_RELEASE")" \
    || cannot_run "no Rust $SCE_RUST_RELEASE, the channel of rust-toolchain.toml, at $(sce_rust_toolchain_dir "$SCE_RUST_RELEASE") (scripts/install_rust.sh --declared $SCE_RUST_RELEASE installs it)"
for program in cargo rustc; do
    said="$("$toolchain/$program" --version)"
    [[ "$said" == "$program $SCE_RUST_RELEASE "* ]] \
        || cannot_run "$toolchain/$program is '$said', and the channel of rust-toolchain.toml is $SCE_RUST_RELEASE"
done
export CARGO="$toolchain/cargo" RUSTC="$toolchain/rustc"

cargo_bazel="$(bash scripts/install_cargo_bazel.sh --where)" \
    || cannot_run "no cargo-bazel to resolve with"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
python3 -I tools/bazel/crate_universe_inputs.py MODULE.bazel "$work"

"$CARGO" fetch --locked
export CARGO_NET_OFFLINE=true

"$cargo_bazel" splice \
    --output-dir "$work/spliced" \
    --splicing-manifest "$work/splicing_manifest.json" \
    --config "$work/config.json" \
    --repository-name sce_crates \
    --nonhermetic-root-bazel-workspace-dir "$REPO_ROOT" \
    --cargo-lockfile "$REPO_ROOT/Cargo.lock" \
    --skip-cargo-lockfile-overwrite

# It writes the hub's BUILD files as well, which Bazel writes for itself.
mkdir "$work/hub"
"$cargo_bazel" generate \
    --repin \
    --metadata "$work/spliced/metadata.json" \
    --cargo-lockfile "$REPO_ROOT/Cargo.lock" \
    --skip-cargo-lockfile-overwrite \
    --config "$work/config.json" \
    --splicing-manifest "$work/splicing_manifest.json" \
    --repository-dir "$work/hub" \
    --nonhermetic-root-bazel-workspace-dir "$REPO_ROOT" \
    --paths-to-track "$work/paths_to_track.json" \
    --warnings-output-path "$work/warnings.json" \
    --hub-packages-output-path "$work/hub_packages.json" \
    --lockfile "$work/cargo-bazel-lock.json"

[[ -s "$work/cargo-bazel-lock.json" ]] || {
    echo "regen_bazel_crates.sh: cargo-bazel resolved the crates and wrote no lock file" >&2
    exit 1
}
[[ "$(<"$work/warnings.json")" == "[]" ]] || cat "$work/warnings.json"
cp "$work/cargo-bazel-lock.json" cargo-bazel-lock.json
echo "wrote cargo-bazel-lock.json: $(wc -c <cargo-bazel-lock.json) bytes"
