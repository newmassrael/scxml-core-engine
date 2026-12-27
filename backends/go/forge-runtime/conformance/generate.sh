#!/bin/bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
#
# Regenerate the Go cross-language conformance artifacts from the shared
# fixture catalog. Two codegen passes, both invoking sce-codegen on
# tests/forge/conformance/fixtures.json:
#
#   1. `generate` per fixture — writes one Go package per SCXML under
#      ./generated/<name>/<name>.go. The package-per-directory layout is a
#      Go language requirement.
#
#   2. `generate-conformance --language go` — renders the test harness
#      itself from the shared template
#      tools/codegen/templates/forge/go/conformance/harness.go.jinja2.
#      The output overwrites numerical_conformance_test.go in this
#      directory. No test scaffolding is hand-maintained.
#
# Adding a fixture means: drop the SCXML under tests/forge/resources/, add
# an entry to fixtures.json and numerical_reference.json, and rerun this
# script.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
source "$REPO_ROOT/scripts/lib/sce_codegen.sh"
RESOURCE_DIR="$REPO_ROOT/tests/forge/resources"
MANIFEST="$REPO_ROOT/tests/forge/conformance/fixtures.json"
OUT_DIR="$SCRIPT_DIR/generated"

# Derive the Go module prefix from go.mod so there is a single source
# of truth for the module path. The module root on disk is
# `backends/go/forge-runtime/` (that's where go.mod lives), and every
# generated fixture ends up in `<root>/conformance/generated/<fixture>/`,
# so the prefix sce-codegen has to prepend to each `<sce:import>` is
# `<module>/conformance/generated`. Parsing it out of go.mod means the
# value cannot drift when the module path changes.
GO_MOD_FILE="$REPO_ROOT/backends/go/forge-runtime/go.mod"
GO_MODULE_ROOT="$(awk '$1 == "module" { print $2; exit }' "$GO_MOD_FILE")"
if [[ -z "$GO_MODULE_ROOT" ]]; then
    echo "error: could not parse 'module' directive from $GO_MOD_FILE" >&2
    exit 1
fi
GO_MODULE_PREFIX="$GO_MODULE_ROOT/conformance/generated"

# Rebuild sce-codegen from the current sce-build sources when the Rust
# toolchain is available (local dev). Cargo's incremental build makes this a
# near-instant no-op when nothing has changed; the value is eliminating the
# stale-binary foot-gun where a schema change in conformance.rs would
# otherwise be silently ignored by a test still calling the old binary. In
# CI, the Go job downloads a pre-built artifact from the build-codegen job
# and cargo is not on PATH — sce_codegen_require then uses the downloaded
# binary as-is and fails loudly if there is none.
if command -v cargo >/dev/null 2>&1; then
    (cd "$REPO_ROOT" && cargo build --bin sce-codegen --features cli -p sce-build)
fi

SCE_CODEGEN="$(sce_codegen_require "$REPO_ROOT")"

# Pull the fixture list from sce-codegen itself so this script needs neither
# python3 nor jq — the Rust binary owns the manifest schema and prints a
# plain newline-separated list.
#
# `--language go` applies the matrix-aware filter (kind ships per backend;
# per-fixture MCU-only codecs like `sce:dma-burst-align` lower to Rust +
# C11 only and would surface as a `MCU-class kind` error here without
# pre-filtering — same gate the cmake/python/kotlin harnesses use).
mapfile -t FIXTURES < <("$SCE_CODEGEN" list-fixtures \
    --manifest "$MANIFEST" \
    --language go \
    --resource-dir "$RESOURCE_DIR" \
    --format plain)
# Each fixture's document, in the same order: a path under RESOURCE_DIR, or
# the `sce:std/...` name of a standard document, which `generate` reads from
# the library it embeds. Asked rather than spelled here, so this script does
# not know where a fixture's document lives. A fixture that gives a generic
# arguments runs the instance they make (docs/adr/0166, D6), and its line is
# the document followed by the flags that give them, tab-separated
# (`--with-arguments`), which `generate` is run with.
mapfile -t DOCUMENTS < <("$SCE_CODEGEN" list-fixtures \
    --manifest "$MANIFEST" \
    --language go \
    --resource-dir "$RESOURCE_DIR" \
    --format plain \
    --documents \
    --with-arguments)
if [[ ${#FIXTURES[@]} -ne ${#DOCUMENTS[@]} ]]; then
    echo "list-fixtures named ${#FIXTURES[@]} fixtures and ${#DOCUMENTS[@]} documents" >&2
    exit 1
fi

# Clean everything except the gitignore so stale fixtures cannot mask drift.
find "$OUT_DIR" -mindepth 1 -not -name .gitignore -exec rm -rf {} +

for i in "${!FIXTURES[@]}"; do
    fixture="${FIXTURES[$i]}"
    pkg_dir="$OUT_DIR/$fixture"
    mkdir -p "$pkg_dir"
    IFS=$'\t' read -r -a document_and_arguments <<< "${DOCUMENTS[$i]}"
    "$SCE_CODEGEN" generate \
        "${document_and_arguments[@]}" \
        --language go \
        --output-dir "$pkg_dir/" \
        --go-module-prefix "$GO_MODULE_PREFIX" >/dev/null
done

# The queue kind's fixtures (RFC §synth-5-P). They assert no numerical oracle
# value, so the catalog does not list them; the queue's package imports its
# element's package by the same prefix, so they are generated into the same
# tree. queue_generated_test.go compiles them against the runtime and uses the
# queues.
QUEUE_FIXTURES=(
    queue_conformance_event
    queue_conformance_spsc
    queue_conformance_scq
    queue_conformance_segmented
    queue_conformance_segmented_many
    queue_conformance_locked
    queue_conformance_sequential
)
for fixture in "${QUEUE_FIXTURES[@]}"; do
    pkg_dir="$OUT_DIR/$fixture"
    mkdir -p "$pkg_dir"
    "$SCE_CODEGEN" generate \
        "$RESOURCE_DIR/$fixture.scxml" \
        --language go \
        --output-dir "$pkg_dir/" \
        --go-module-prefix "$GO_MODULE_PREFIX" >/dev/null
done

# Generate the documents named as ONE document set and lay out what it writes as
# Go requires, one package to a directory. `orchestrate` compiles a set and
# writes every file into one directory; each file is moved into the directory
# its own `package` clause names, which is the document's snake-cased name and
# the directory its importers' import line names below GO_MODULE_PREFIX
# (`forge_unit_dir` in sce-build/crates/emit/src/forge/generator.rs). The file's name is
# the generator's (sce-build/src/go_file_name.rs shifts one Go would read as a
# build target), so it is never spelled here. A document of the set the run
# wrote no package for is refused by name.
generate_go_set() {
    local stage="$OUT_DIR/.set-stage"
    rm -rf "$stage"
    mkdir -p "$stage"
    local documents=()
    local document
    for document in "$@"; do
        documents+=(--forge "$document")
    done
    "$SCE_CODEGEN" orchestrate \
        "${documents[@]}" \
        --language go \
        --output-dir "$stage" \
        --go-module-prefix "$GO_MODULE_PREFIX" >/dev/null
    local written package
    while IFS= read -r -d '' written; do
        package="$(awk '$1 == "package" { print $2; exit }' "$written")"
        if [[ -z "$package" ]]; then
            echo "error: $written declares no package" >&2
            exit 1
        fi
        mkdir -p "$OUT_DIR/$package"
        mv "$written" "$OUT_DIR/$package/"
    done < <(find "$stage" -maxdepth 1 -type f -name '*.go' -print0)
    rm -rf "$stage"
    local name
    for document in "$@"; do
        name="$(basename "$document" .scxml)"
        if [[ ! -d "$OUT_DIR/$name" ]]; then
            echo "error: the set wrote no package for $document" >&2
            exit 1
        fi
    done
}

# The broadcast-log kind's fixtures (ADR 0062): three logs and the two elements
# they store. A log is generated from its document SET and never alone, because a
# slot is sized from the element document's largest encoded size, which only the
# set compile reads (a single-document `generate` of a log is refused, naming
# what is missing). They assert no numerical oracle value, so the catalog does
# not list them; broadcast_log_generated_test.go compiles them against the
# runtime and uses the logs.
BROADCAST_LOG_FIXTURES=(
    broadcast_log_conformance_event
    broadcast_log_conformance_record
    broadcast_log_conformance_literal
    broadcast_log_conformance_bounded
)
broadcast_log_documents=()
for fixture in "${BROADCAST_LOG_FIXTURES[@]}"; do
    broadcast_log_documents+=("$RESOURCE_DIR/$fixture.scxml")
done
generate_go_set "${broadcast_log_documents[@]}"

# The logs over elements whose codec asks its caller for what its wire form does
# not carry (ADR 0062, "Caller inputs are part of the element"): a flag input,
# and a variant whose tag the caller gives. The six documents are shared by every
# backend's conformance lane, so they are in
# tests/forge/conformance/broadcast_log_context/ and not in the resources, whose
# documents the generated trees' source hash reads. They are generated as one set,
# like the logs above. broadcast_log_context_generated_test.go compiles them
# against the runtime and uses the two logs.
BROADCAST_LOG_CONTEXT_DIR="$REPO_ROOT/tests/forge/conformance/broadcast_log_context"
BROADCAST_LOG_CONTEXT_FIXTURES=(
    broadcast_log_conformance_flagged_event
    broadcast_log_conformance_flagged
    broadcast_log_conformance_choice_small
    broadcast_log_conformance_choice_large
    broadcast_log_conformance_choice
    broadcast_log_conformance_chosen
)
broadcast_log_context_documents=()
for fixture in "${BROADCAST_LOG_CONTEXT_FIXTURES[@]}"; do
    broadcast_log_context_documents+=("$BROADCAST_LOG_CONTEXT_DIR/$fixture.scxml")
done
generate_go_set "${broadcast_log_context_documents[@]}"

# A log and its element named with endings Go reads as build targets (`_linux`,
# `_arm`), which the generator writes to files named `<name>_.go`: the set the
# layout above is held to, since a file name spelled from the document's would
# miss both. Go-only, so they live beside this script.
# broadcast_log_target_named_generated_test.go compiles both packages and uses the
# log.
TARGET_NAMED_DIR="$SCRIPT_DIR/target_named"
generate_go_set \
    "$TARGET_NAMED_DIR/broadcast_log_target_named_arm.scxml" \
    "$TARGET_NAMED_DIR/broadcast_log_target_named_linux.scxml"

# Render the test harness itself from the shared template.
"$SCE_CODEGEN" generate-conformance \
    --language go \
    --manifest "$MANIFEST" \
    --output-dir "$SCRIPT_DIR" >/dev/null

echo "Generated ${#FIXTURES[@]} Go fixtures and harness under $OUT_DIR"

# Smoke check: every generated package must compile. Byte-goldens
# cannot catch semantic bugs that only surface at `go build` time — see
# feedback memory `byte_goldens_not_compile.md`. Running `go build` on
# the freshly generated tree turns silent drift into a hard error in
# the same script that produced the drift.
echo "Compiling generated Go packages..."
(cd "$REPO_ROOT/backends/go/forge-runtime" && go build ./conformance/...)
echo "go build ./conformance/... OK"
