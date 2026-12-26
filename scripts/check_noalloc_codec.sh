#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Verify-before-ship gate for the borrowed zero-copy codec round:
# proves that SCE-generated scalar codecs compile under `no_std`
# WITHOUT the `alloc` feature. The generated codec structs hold
# borrowed zero-copy views (`&'a [u8]` / `&'a str`) and declare every
# `Vec` / `VecSink` / `encode_to_vec` site inside the runtime's
# `with_alloc!`, which gives nothing where the runtime is built without
# `alloc` (docs/adr/0053, amendment of 2026-12-07), so the decode + sink-based encode path
# is reachable on a heap-free MCU target. This is the SCE-side mirror
# of the consumer build that motivated the round (a downstream
# codec crate failing `--no-default-features`).
#
# Scope: scalar codecs (Tail / LengthRef byte views) AND list-bearing
# codecs (RFC §synth-5-B B2 repeat / B3 tlv-chain). The latter are now heap-
# free via `BoundedList<Body<'a>, MAX, Inline>` bounded inline storage (the
# Rust mirror of the C11 `T elems[MAX]; len` shape), so they compile
# under `no_std` without `alloc` too — list elements decode into fixed
# capacity, with `CodecError::TooManyElements` on overflow instead of a
# heap grow. Single-codec embed needs no list storage and was already
# no-alloc after the scalar round.
#
# The same build also compiles the generated algorithms over a record that holds
# bounded text (`sce:std/text/*`, SCE_FORGE.md §4.12): the record's string field is
# the `SceString<N, S>` of `sce-portable-bytes` and the list the algorithm builds
# is a `BoundedList<T, N, S>` in the storage of its caller's destination, which a
# caller with no allocator holds `Inline`, so none of them reaches the heap when
# the `alloc` feature is off (docs/adr/0086, section 16.3). The algorithms are read from the tree the machine
# scenarios compile, `rust-static-datamodel`, materialized here as its actions
# write it (docs/adr/0097), so a change to how the generator spells that text is
# judged here too.
#
# A crate of its own holds a text codec (docs/adr/0163) read from the same tree:
# the unit of the codec, the units of its type, and a host function that calls
# the unit's `read` in a workspace on its stack (docs/adr/0208). It depends on
# the runtime with the feature `grammar-text` and without `alloc`, so a binder
# or an entry point that reaches the heap, or names `std`, does not compile.
#
# And it compiles a machine that declares graphs over its tables
# (docs/adr/0165, step 6 of its order of work), generated with `--no-std` as a
# bare-metal crate takes it: a statement over a graph is lent the working
# storage the machine keeps, writes its results into the machine's own bounded
# tables, and calls the library of the forge runtime
# (`sce_forge_runtime::graph`), none of which reaches an allocator.
#
# Usage (from repo root):  scripts/check_noalloc_codec.sh

set -euo pipefail

REPO_ROOT="$(git rev-parse --show-toplevel)"
cd "$REPO_ROOT"

EXPECTED="tests/forge/expected"
RUNTIME="$REPO_ROOT/backends/rust/forge-runtime"
PORTABLE="$REPO_ROOT/backends/rust/portable-bytes"

# Build dir under target/ (gitignored) so the workspace stays clean.
WORK="$REPO_ROOT/target/noalloc_codec_check"
rm -rf "$WORK"
mkdir -p "$WORK/src"

# The text algorithms, as the tree's actions write them: no checkout holds the
# tree, which the test crate's build script writes into its OUT_DIR.
source "$REPO_ROOT/scripts/lib/sce_build_jobs.sh"
source "$REPO_ROOT/scripts/lib/sce_codegen.sh"
CODEGEN="$(sce_codegen_require "$REPO_ROOT")"
TREES="$WORK/trees"
"$CODEGEN" materialize rust-static-datamodel --into "$TREES" --jobs "$(sce_build_jobs_value)"
ALGORITHM_EXPECTED="$TREES/backends/rust/scenarios/src/integration/static_datamodel"

# List-free borrowed scalar codecs. Each is its own module file loaded
# via `#[path] mod`, which keeps the golden's leading `#![doc]` inner
# attribute valid (textual `include!` would reject it).
CODECS=(
    codec_tail
    codec_length_ref_uint16_le
    codec_length_ref_uint16_be
    codec_length_ref_uint32_le
    # List-bearing codecs (RFC §synth-5-B B2 repeat / B3 tlv-chain) — no-alloc
    # via BoundedList<T, N, Inline> storage. Each pulls its element
    # codec as a sibling module (the golden's `use super::<elem>`).
    codec_repeat_elem
    codec_repeat_basic
    codec_until_eof_basic
    codec_tlv_entry
    codec_tlv_chain_basic
)

# Generated algorithms over a record that holds bounded text: the record's
# schema first, as each algorithm names it as a sibling (`use super::text_slot`).
ALGORITHMS=(
    text_slot
    text_slot_latest
    text_slot_retitled
    text_slot_holds
    mv_value
    mv_value_holds
    mv_value_keep
    mv_value_drop
)

cat > "$WORK/Cargo.toml" <<EOF
[package]
name = "sce_noalloc_codec_check"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
sce-forge-runtime = { path = "$RUNTIME", default-features = false }
sce-portable-bytes = { path = "$PORTABLE", default-features = false }

# No feature of this crate: a generated unit names none of the crate that
# includes it (docs/adr/0053, amendment of 2026-12-07). Its heap facades exist
# where the runtime is built with \`alloc\`, which this gate leaves off.

[workspace]
EOF

{
    echo '#![no_std]'
    echo '#![allow(dead_code)]'
    for c in "${CODECS[@]}"; do
        echo "#[path = \"${c}.rs\"]"
        echo "pub mod ${c};"
    done
    for a in "${ALGORITHMS[@]}"; do
        echo "#[path = \"${a}.rs\"]"
        echo "pub mod ${a};"
    done
} > "$WORK/src/lib.rs"

for c in "${CODECS[@]}"; do
    cp "$EXPECTED/${c}.rs" "$WORK/src/${c}.rs"
done
for a in "${ALGORITHMS[@]}"; do
    cp "$ALGORITHM_EXPECTED/${a}.rs" "$WORK/src/${a}.rs"
done

echo "==> Compiling ${#CODECS[@]} borrowed scalar codecs and ${#ALGORITHMS[@]} text algorithm files with --no-default-features (no_std, no alloc)"
( cd "$WORK" && cargo build --no-default-features )

echo "OK: scalar + list-bearing (repeat / tlv-chain) codecs and the text algorithms compile no_std without alloc."

# A text codec (docs/adr/0163): the unit of the codec, then every unit of the
# type it reads into, each naming the others as siblings (`super::<name>`). The
# host module is written here and not generated: it is the caller a consumer
# with no allocator writes, and names the entry point, the workspace and the
# value, and no site, plan or binder (docs/adr/0208).
TEXT_CODEC_UNITS=(
    codec_semver_text
    semver_version
    union_semver_identifier
    enum_semver_identifier_kind
    semver_numeric
    semver_alphanumeric
)
TEXT_WORK="$REPO_ROOT/target/noalloc_text_codec_check"
rm -rf "$TEXT_WORK"
mkdir -p "$TEXT_WORK/src"
cat > "$TEXT_WORK/Cargo.toml" <<EOF
[package]
name = "sce_noalloc_text_codec_check"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
sce-forge-runtime = { path = "$RUNTIME", default-features = false, features = ["grammar-text"] }
sce-portable-bytes = { path = "$PORTABLE", default-features = false }

[features]
alloc = ["sce-forge-runtime/alloc", "sce-portable-bytes/alloc"]

[workspace]
EOF
{
    echo '#![no_std]'
    echo '#![allow(dead_code)]'
    for u in "${TEXT_CODEC_UNITS[@]}"; do
        echo "#[path = \"${u}.rs\"]"
        echo "pub mod ${u};"
        cp "$ALGORITHM_EXPECTED/${u}.rs" "$TEXT_WORK/src/${u}.rs"
    done
    echo 'pub mod host;'
} > "$TEXT_WORK/src/lib.rs"
cat > "$TEXT_WORK/src/host.rs" <<'EOF'
//! A caller with no allocator: the workspace is a value on its stack, sized by
//! the unit for the longest text the caller reads, and the version is held in
//! the value itself.

use crate::codec_semver_text::{read, workspace_bytes, Value, Workspace};
use sce_forge_runtime::grammar::text::Code;
use sce_portable_bytes::Inline;

/// The longest text this caller reads, in bytes.
const LONGEST: usize = 64;

/// The major number of the version `text` is, or why the read was refused.
pub fn major(text: &str) -> Result<u64, Code> {
    let mut workspace = Workspace::<{ workspace_bytes(LONGEST) }>::new();
    let version: Value<Inline> =
        read(text, &mut workspace).map_err(|refusal| refusal.code())?;
    Ok(version.major)
}
EOF

echo "==> Compiling the ${#TEXT_CODEC_UNITS[@]} units of the text codec codec_semver_text and a host that calls its read, with --no-default-features (no_std, no alloc)"
( cd "$TEXT_WORK" && cargo build --no-default-features )

echo "OK: a text codec's unit and a caller of its read compile no_std without alloc."
rm -rf "$TEXT_WORK"
rm -rf "$WORK"

# The views (`generate --views`, docs/adr/0049) are for the same tier: a view
# holds a list as a span of the frame, so a codec that holds a list needs
# nothing from an allocator to be read through one. Every committed view golden
# is its own `#[path] mod` of one crate, since a parent's view names the view of
# each codec it uses.
VIEWS="$EXPECTED/views"
VIEW_WORK="$REPO_ROOT/target/noalloc_codec_views_check"
rm -rf "$VIEW_WORK"
mkdir -p "$VIEW_WORK/src"
cat > "$VIEW_WORK/Cargo.toml" <<EOF
[package]
name = "sce_noalloc_codec_views_check"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
sce-forge-runtime = { path = "$RUNTIME", default-features = false }
sce-portable-bytes = { path = "$PORTABLE", default-features = false }

[workspace]
EOF
# The bodies the views share are a module of their own beside them,
# `shared_bodies` (docs/adr/0225, D6); a directory whose codecs share none
# holds no such file.
VIEW_MODULES=()
for f in "$VIEWS"/codec_*.rs; do
    VIEW_MODULES+=("$(basename "$f" .rs)")
done
if [[ -f "$VIEWS/shared_bodies.rs" ]]; then
    VIEW_MODULES+=(shared_bodies)
fi
{
    echo '#![no_std]'
    echo '#![allow(dead_code)]'
    for b in "${VIEW_MODULES[@]}"; do
        echo "#[path = \"${b}.rs\"]"
        echo "pub mod ${b};"
        cp "$VIEWS/${b}.rs" "$VIEW_WORK/src/${b}.rs"
    done
} > "$VIEW_WORK/src/lib.rs"

echo "==> Compiling the committed codec views with --no-default-features (no_std, no alloc)"
( cd "$VIEW_WORK" && cargo build --no-default-features )

echo "OK: the codec views compile no_std without alloc."
rm -rf "$VIEW_WORK"

# A machine that declares graphs over its tables (docs/adr/0165): the router's
# table of `sce-build/tests/fixtures/graph_machine/`, generated with `--no-std`
# and with every document it imports, each a module beside it that the machine
# names through `super::` (the record its map of links holds is held in the
# type that record's unit declares, docs/adr/0108, D6 item 4). The engine is
# built as a bare-metal crate builds it, with no feature (docs/adr/0053), and
# the forge runtime and the portable bytes crate without `alloc`, so a
# statement over a graph that reached the heap, in what the generator prints
# or in the library it calls, does not compile here.
GRAPH_MACHINE="sce-build/tests/fixtures/graph_machine/router_table.scxml"
GRAPH_WORK="$REPO_ROOT/target/noalloc_graph_machine_check"
rm -rf "$GRAPH_WORK"
mkdir -p "$GRAPH_WORK/src"
"$CODEGEN" --workspace-root "$REPO_ROOT" generate --with-imports "$GRAPH_MACHINE" \
    -l rust --no-std -o "$GRAPH_WORK/src"
[[ -f "$GRAPH_WORK/src/router_table_sm.rs" ]] || {
    echo "FAIL: generating $GRAPH_MACHINE wrote no router_table_sm.rs" >&2
    exit 1
}
# `#![no_std]` is an attribute of a crate, which the machine is when a
# bare-metal crate takes its file as its root. Here it is a module among the
# units it names, and the crate's root says it.
sed -i '/^#!\[no_std\]$/d' "$GRAPH_WORK/src/router_table_sm.rs"
GRAPH_MODULES=()
for f in "$GRAPH_WORK"/src/*.rs; do
    GRAPH_MODULES+=("$(basename "$f" .rs)")
done
cat > "$GRAPH_WORK/Cargo.toml" <<EOF
[package]
name = "sce_noalloc_graph_machine_check"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
sce-rust-runtime = { path = "$REPO_ROOT/backends/rust/runtime", default-features = false }
sce-forge-runtime = { path = "$RUNTIME", default-features = false }
sce-portable-bytes = { path = "$PORTABLE", default-features = false }

[features]
alloc = ["sce-forge-runtime/alloc", "sce-portable-bytes/alloc"]

[workspace]
EOF
{
    echo '#![no_std]'
    echo '#![allow(dead_code)]'
    for m in "${GRAPH_MODULES[@]}"; do
        echo "#[path = \"${m}.rs\"]"
        echo "pub mod ${m};"
    done
} > "$GRAPH_WORK/src/lib.rs"

echo "==> Compiling the ${#GRAPH_MODULES[@]} modules generated from $GRAPH_MACHINE with --no-default-features (no_std, no alloc)"
( cd "$GRAPH_WORK" && cargo build --no-default-features )

echo "OK: a machine that declares graphs over its tables compiles no_std without alloc."
rm -rf "$GRAPH_WORK"
