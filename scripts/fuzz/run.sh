#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Run the coverage-guided fuzzer (libFuzzer, through cargo-fuzz) on what the trust, relay and group key
# code of a shared list read (backends/rust/assurance/fuzz). The targets are those the seeded tests of
# backends/rust/assurance run; here an input that reaches code no earlier input reached is kept and
# changed further, so that a night finds what a seeded run of a push cannot.
#
#   scripts/fuzz/run.sh [--seconds N] [target ...]
#
# With no target, every target runs for N seconds each (default 60). Each starts from what the target
# reads when it is true (exported by the `export_seed_corpus` example). What the fuzzer keeps is in
# ${SCE_FUZZ_HOME:-~/.cache/sce-fuzz}/<target>, so a later run continues from it; an input that made a
# target panic is left in the crate's fuzz/artifacts/<target>/ and the script exits 1.
#
# Needs `cargo install cargo-fuzz --locked`, and runs it on the nightly
# scripts/lib/rust_toolchains.sh pins (`SCE_RUST_NIGHTLY`), which rustup installs
# on first use: cargo-fuzz builds with `-Zsanitizer`, which only a nightly takes,
# and a bare `+nightly` is whichever nightly rustup last fetched, so a finding
# could not be built again on the compiler that made it.
#
# Exits 2 when the fuzzer cannot be run as a build of this tree: cargo-fuzz is
# missing, or the fuzzer does not resolve to the workspace's versions.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# shellcheck source=../lib/rust_toolchains.sh
source "$root/scripts/lib/rust_toolchains.sh"
crate="$root/backends/rust/assurance"
home="${SCE_FUZZ_HOME:-$HOME/.cache/sce-fuzz}"
seconds=60
targets=()

while [[ $# -gt 0 ]]; do
    case "$1" in
        --seconds)
            seconds="$2"
            shift 2
            ;;
        *)
            targets+=("$1")
            shift
            ;;
    esac
done

if ! command -v cargo-fuzz >/dev/null 2>&1; then
    echo "run.sh: cargo-fuzz is not installed (cargo install cargo-fuzz --locked)" >&2
    exit 2
fi

if [[ ${#targets[@]} -eq 0 ]]; then
    for file in "$crate"/fuzz/fuzz_targets/*.rs; do
        name="$(basename "$file" .rs)"
        targets+=("${name//_/-}")
    done
fi

# The fuzzer is built with the versions the product is. Its crate is a workspace of
# its own, so cargo would resolve it by itself, to whatever the registry offers that
# day; the tree keeps no lock file of it, and each run starts from a copy of the
# workspace's. Cargo adds to the copy what only the fuzzer needs, without the
# network. A copy it cannot add to that way ends the script, and so does one in which
# a crate of the workspace came out at a version the workspace does not have.
lock="$crate/fuzz/Cargo.lock"
cp "$root/Cargo.lock" "$lock"
if ! cargo +"$SCE_RUST_NIGHTLY" tree --offline --manifest-path "$crate/fuzz/Cargo.toml" >/dev/null; then
    {
        echo "run.sh: cargo cannot resolve the fuzzer from the workspace's lock file without the network (its reason is above)"
        echo "run.sh: when a crate is not on this machine yet, fetch it and run this again:"
        echo "run.sh:   cargo +$SCE_RUST_NIGHTLY fetch --manifest-path $crate/fuzz/Cargo.toml"
    } >&2
    exit 2
fi
# Each crate of a registry the fuzzer resolved to, against those of the workspace:
# `moved` where the workspace has the crate at other versions, `own` where it has none.
compared="$(awk -F'"' '
    /^name = /    { name = $2 }
    /^version = / { version = $2 }
    /^source = / {
        if (FNR == NR) { held[name, version]; known[name] }
        else if (!(name in known)) print "own " name " " version
        else if (!((name, version) in held)) print "moved " name " " version
    }
' "$root/Cargo.lock" "$lock")"
moved="$(sed -n 's/^moved /  /p' <<<"$compared")"
if [[ -n "$moved" ]]; then
    {
        echo "run.sh: the fuzzer resolves to versions the workspace's lock file does not hold, so it would not run what the product runs:"
        echo "$moved"
    } >&2
    exit 2
fi
echo "== built with the workspace's versions, and for the fuzzer alone:"
sed -n 's/^own /  /p' <<<"$compared"

seeds="$(mktemp -d)"
trap 'rm -rf "$seeds"' EXIT
(cd "$crate" && cargo run --locked --quiet --example export_seed_corpus -- "$seeds" >/dev/null)

status=0
for name in "${targets[@]}"; do
    file="${name//-/_}"
    corpus="$home/$name"
    mkdir -p "$corpus"
    cp -n "$seeds/$name"/* "$corpus"/
    echo "== $name: ${seconds}s from $(find "$corpus" -type f | wc -l) inputs"
    if ! (cd "$crate" && CARGO_NET_OFFLINE=true cargo +"$SCE_RUST_NIGHTLY" fuzz run "$file" "$corpus" -- \
        -max_total_time="$seconds" -rss_limit_mb=4096 -print_final_stats=1); then
        echo "run.sh: $name found an input that makes it fail; see $crate/fuzz/artifacts/$file/" >&2
        status=1
    fi
done
exit "$status"
