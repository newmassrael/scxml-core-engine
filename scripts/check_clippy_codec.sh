#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Clippy gate for SCE-generated Rust codecs. Proves that EVERY committed
# codec golden passes `cargo clippy` with no warning and the `alloc`
# feature ON — the configuration a downstream consumer
# builds them in. SCE's workspace clippy gate
# (clippy-check.yml) only covers hand-written `src/`; the generated codec
# `.rs` are golden text files, not workspace members, so without this gate
# clippy regressions in the codegen reach the consumer undetected (the
# rustc-green / consumer-clippy-red gap). No blanket `#![allow]` — the
# codegen emits clippy-clean Rust; the only suppression is a targeted
# per-item `#[allow(clippy::eq_op, clippy::assertions_on_constants)]` on the
# deliberate DMA-alignment compile-time drift guard, which clippy cannot
# model (it sees only codegen-baked integer literals).
#
# Complements check_noalloc_codec.sh, which proves the borrowed path
# compiles `--no-default-features`; this gate proves the alloc-ON path
# (owned projection included) is lint-clean.
#
# Usage (from repo root):  scripts/check_clippy_codec.sh [goldens-dir]

set -euo pipefail

REPO_ROOT="$(git rev-parse --show-toplevel)"
cd "$REPO_ROOT"

# Cargo refuses what clippy warns of, whoever runs this script.
source "$REPO_ROOT/scripts/lib/rust_warnings.sh"

# The directory of goldens to lint: the ordinary ones by default, or the
# `views/` family, which is generated with `--views` and so is a crate of its
# own (a parent's view names the view of every codec it uses, which the
# ordinary goldens do not have).
EXPECTED="${1:-tests/forge/expected}"
RUNTIME="$REPO_ROOT/backends/rust/forge-runtime"

# Build dir under target/ (gitignored) so the workspace stays clean.
WORK="$REPO_ROOT/target/clippy_codec_check_$(basename "$EXPECTED")"
rm -rf "$WORK"
mkdir -p "$WORK/src"

cat > "$WORK/Cargo.toml" <<EOF
[package]
name = "sce_clippy_codec_check"
version = "0.0.0"
edition = "2021"
publish = false

# alloc ON for the runtime: matches the downstream consumer build and
# exercises the heap-backed facades (\`encode_to_vec\`) and the owned
# projection's heap storage as well as the borrowed views. The facades exist
# where the runtime is built with \`alloc\` (docs/adr/0053, amendment of
# 2026-12-07), so this crate declares no feature of its own, as no consumer
# does.
[dependencies]
sce-forge-runtime = { path = "$RUNTIME", default-features = false, features = ["alloc"] }

[workspace]
EOF

# Every committed codec golden, EXCEPT the *_test.rs round-trip sidecars
# (those are test harnesses, not codecs). Each loads as its own
# `#[path] mod` so the golden's leading `#![doc]` inner attribute stays
# valid and any sibling `use super::<elem>` element-codec reference
# resolves against the shared crate root. The bodies the codecs of the
# directory share are a module of their own beside them, `shared_bodies`
# (docs/adr/0225, D6); a directory whose codecs share none holds no such file.
modules=()
for f in "$EXPECTED"/codec_*.rs; do
    b="$(basename "$f" .rs)"
    case "$b" in *_test) continue;; esac
    modules+=("$b")
done
count="${#modules[@]}"
if [[ -f "$EXPECTED/shared_bodies.rs" ]]; then
    modules+=(shared_bodies)
fi

{
    echo '#![allow(dead_code)]'
    for b in "${modules[@]}"; do
        echo "#[path = \"${b}.rs\"]"
        echo "pub mod ${b};"
    done
} > "$WORK/src/lib.rs"

for b in "${modules[@]}"; do
    cp "$EXPECTED/${b}.rs" "$WORK/src/${b}.rs"
done

echo "==> Linting ${count} generated codec goldens with cargo clippy, every warning refused (alloc on)"
( cd "$WORK" && cargo clippy --quiet --keep-going -- --cap-lints warn )

echo "OK: all ${count} generated codecs pass cargo clippy with no warning (alloc on)."
rm -rf "$WORK"
