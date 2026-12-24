#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Build the generator to be given to other runs: `bin/sce-codegen`, where a run
# that was given one finds it (`SCE_CODEGEN_PRODUCT` in
# scripts/lib/sce_codegen.sh).
#
#   scripts/build_codegen_product.sh
#
# It is the program `cargo build --bin sce-codegen --features cli` makes, in the
# profile every other build of it uses, and its bytes are a function of the
# sources alone. A run that reads it is keyed on those bytes, so two builds of
# one source that differed would each start again every run that reads it.
# Where the build of a developer's checkout falls short of that, this one adds:
#
#   - Cargo's home is in no path the file names, as in every build here
#     (scripts/lib/reproducible_paths.sh). Both that and the checkout are looked
#     for in the file before it is handed out.
#   - No debug info. It holds the checkout as its compilation directory, which no
#     stable flag maps, and it is most of the file's size. The linker leaves it
#     out (`-C strip=debuginfo`), so the build ID it computes over what it writes
#     holds none of it either. The flag is handed to the program's own crate
#     (`cargo rustc`) and reaches no library under it.
#   - No incremental compilation, whose partition of a crate rests on the
#     compilations before it.
#   - `--locked`: a dependency is what Cargo.lock names by its checksum, or the
#     build fails.

set -euo pipefail

REPO_ROOT="$(git rev-parse --show-toplevel)"
cd "$REPO_ROOT"
source "$REPO_ROOT/scripts/lib/sce_codegen.sh"

refuse() {
    printf 'error: %s\n' "$1" >&2
    rm -f "$SCE_CODEGEN_PRODUCT"
    exit 1
}

# One left from before is not this build's, whatever comes of it.
rm -f "$SCE_CODEGEN_PRODUCT"

[[ -n "${SCE_CARGO_HOME_MAPPED:-}" ]] \
    || refuse "Cargo's home was not mapped (scripts/lib/reproducible_paths.sh said why above), so sce-codegen would carry it"

export CARGO_INCREMENTAL=0
cargo rustc --locked --bin sce-codegen --features cli -p sce-build -- -C strip=debuginfo \
    || refuse "the sce-codegen build failed"
built="$(sce_codegen_built "$REPO_ROOT")" \
    || refuse "the build left no sce-codegen under target/"

IFS=: read -r -a homes <<<"$SCE_CARGO_HOME_MAPPED"
named="$(sce_paths_named_in "$built" "${homes[@]}" "$REPO_ROOT" "$(pwd -P)")" \
    || refuse "could not read $built"
[[ -z "$named" ]] \
    || refuse "$built names ${named//$'\n'/, }: the path of a machine or a checkout is compiled into it (scripts/gates/codegen-build.sh says how one comes in)"

mkdir -p "$(dirname "$SCE_CODEGEN_PRODUCT")"
cp "$built" "$SCE_CODEGEN_PRODUCT"
chmod 755 "$SCE_CODEGEN_PRODUCT"
# Asked as every reader asks it: a program its readers would pass over is not
# handed out, and what it answers is said here.
sce_codegen_given "$REPO_ROOT" >/dev/null \
    || refuse "$SCE_CODEGEN_PRODUCT does not answer for the sources it was built from"
printf 'built %s (%s bytes)\n' "$SCE_CODEGEN_PRODUCT" "$(wc -c <"$SCE_CODEGEN_PRODUCT" | tr -d ' ')" >&2
