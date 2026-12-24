#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
#
# emit_embed_manifest.sh — generate embed/MANIFEST.json from embed/include/**/*.h.
#
# Each public header is parsed by clang into a JSON AST, then filtered to
# the declarations whose defining file lives under embed/include/. The
# merged, deduplicated, sorted result is the embed API surface manifest.
#
# Self-contained invariant: every header must compile standalone (one TU
# per header). On any clang parse error the script aborts — see
# process_one's fail-fast block — because clang's degraded AST silently
# substitutes placeholder types for unresolved templates and would yield
# a manifest that varies with the parse environment's include path.
# scripts/test_emit_manifest_fail_fast.sh is the regression TC; pre-push
# Stage 1c invokes it.
#
# Consumers vendoring embed/ compare the old vs new MANIFEST.json via
# `diff` to spot upstream API changes before re-sync; see docs/EMBED_MANIFEST.md.
#
# Which headers are parsed, with which flags, and what the manifest was made
# from are said by scripts/embed_manifest.py, which this script asks: the same
# program that puts the headers into the package and that a landing asks
# whether anything a scan reads has moved.
#
# Usage:
#   scripts/emit_embed_manifest.sh [-d EMBED_DIR]
#   EMBED_DIR defaults to ./embed/ relative to the repo root.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCE_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
EMBED_DIR="${SCE_ROOT}/embed"
# Exported: scripts/embed_manifest.py asks the same clang what a scan reads.
export CLANG="${CLANG:-clang++-19}"
# shellcheck source=scripts/lib/sce_build_jobs.sh
source "${SCRIPT_DIR}/lib/sce_build_jobs.sh"

while [[ $# -gt 0 ]]; do
    case "$1" in
        -d|--embed-dir)
            EMBED_DIR="$2"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 [-d EMBED_DIR]"
            echo "  -d DIR   Embed package root (default: ./embed/)"
            echo ""
            echo "Environment:"
            echo "  CLANG    C++ compiler with AST dump support (default: clang++-19)"
            echo "  JOBS     Headers parsed at once (default: what this run may use,"
            echo "           scripts/lib/sce_build_jobs.sh)"
            exit 0
            ;;
        *)
            echo "ERROR: unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

if ! command -v "${CLANG}" >/dev/null 2>&1; then
    echo "ERROR: ${CLANG} not on PATH. Install clang-19 or override via CLANG=..." >&2
    exit 1
fi

if [[ ! -d "${EMBED_DIR}/include" ]]; then
    echo "ERROR: ${EMBED_DIR}/include not found. Run scripts/package_embed.sh first." >&2
    exit 1
fi
# One spelling of the package's directory: the filter keeps the declarations of
# the files below it by comparing the path clang prints with this one.
EMBED_DIR="$(cd "${EMBED_DIR}" && pwd)"
INCLUDE_DIR="${EMBED_DIR}/include"
MANIFEST="${EMBED_DIR}/MANIFEST.json"
FILTER="${SCRIPT_DIR}/_embed_manifest_filter.py"

if [[ ! -f "${FILTER}" ]]; then
    echo "ERROR: filter helper ${FILTER} missing." >&2
    exit 1
fi

# The headers to parse and the flags clang reads them with, as
# scripts/embed_manifest.py names them, the one place that does: what it says
# clang reads (the stamp) and what clang is given here cannot come apart. Read
# into a variable first: a process substitution's failure is lost, and an empty
# list would reach clang as no -I at all.
#
# The flags hold the include directories: the package's own, and the trees of
# the dependencies a public header includes and the package does not carry,
# since the consumer provides each (quickjs for scripting/JSEngine.h,
# cpp-httplib for events/HttpResponseUtils.h). This emitter is a tool of the
# source repository, so reaching into those trees is deliberate. Asking for
# them here, once and before any header, is what fails where the store holds no
# tree and may not download one (SCE_THIRD_PARTY_OFFLINE), with the command
# that populates it.
HEADERS_TEXT="$(python3 "${SCRIPT_DIR}/embed_manifest.py" headers "${EMBED_DIR}")"
if [[ -z "${HEADERS_TEXT}" ]]; then
    echo "ERROR: no headers found under ${INCLUDE_DIR}" >&2
    exit 1
fi
mapfile -t HEADERS <<< "${HEADERS_TEXT}"
CLANG_FLAGS_TEXT="$(python3 "${SCRIPT_DIR}/embed_manifest.py" clang-flags "${EMBED_DIR}")"
mapfile -t CLANG_FLAGS <<< "${CLANG_FLAGS_TEXT}"

# As many headers at once as this run may use of the machine: the cores a bx
# action was granted, and otherwise what the machine has free
# (scripts/lib/sce_build_jobs.sh). A header takes one core and up to half a
# gigabyte, clang writing the dump and the filter reading it one declaration at
# a time; while the filter held a dump whole, the largest took 3 GB, and a
# number fixed low was what kept a machine from running out.
JOBS="${JOBS:-$(sce_build_jobs_value)}"

echo "Scanning ${#HEADERS[@]} headers with ${CLANG} (JOBS=${JOBS})..."

TMP_WORK_DIR="$(mktemp -d --suffix=.embed-manifest)"
TMP_LINES="$(mktemp --suffix=.jsonl)"
trap 'rm -rf "${TMP_WORK_DIR}"; rm -f "${TMP_LINES}"' EXIT

# Each header is parsed standalone (one TU per header) and must compile
# cleanly — see process_one's fail-fast block below. Aborting on clang
# parse error keeps the manifest a pure function of the source headers
# rather than the parse environment's system include path.
#
# Workers write per-header outputs into TMP_WORK_DIR so xargs -P >1 has no
# shared-file race; the merge below appends in deterministic HEADERS order
# so byte-output is identical to the prior serial implementation.
#
# Its arguments are everything it reads: xargs starts a fresh `bash -c` for
# each header, which inherits no variable that was not exported, and a path
# read from the parent's would be empty there. That once left the quickjs -I
# naming no tree, which passed where the system held the headers and failed
# only in CI. The clang flags stand between the four names and the header,
# which xargs puts last.
process_one() {
    local include_dir="$1"
    local clang_bin="$2"
    local filter="$3"
    local work_dir="$4"
    local clang_flags=("${@:5:$#-5}")
    local header="${!#}"

    local rel="${header#${include_dir}/}"
    local key="${rel//\//__}"
    local out_lines="${work_dir}/${key}.jsonl"
    local clang_stderr
    clang_stderr="$(mktemp)"
    set +e
    # -H: clang writes the include tree to stderr (lines like
    # `. /path/to/header.h`). After a successful parse we scan that trace
    # for paths under /usr/local/include — see the pollution check below
    # the parse — so a host with a stale `make install`'d SCE at
    # /usr/local/include/ can no longer mask a missing entry in
    # SCE_BASE_INCLUDE_DIRS. Without this guard the local emit silently
    # falls through to /usr/local/include/<dir>/X.h when embed/include/
    # is missing <dir>, and CI (no /usr/local/include/SCE/) is the first
    # to notice. The check enforces identical include-resolution rules
    # locally and on CI.
    "${clang_bin}" \
        -H \
        -Xclang -ast-dump=json \
        -fsyntax-only \
        "${clang_flags[@]}" \
        "${header}" 2>"${clang_stderr}" \
        | python3 "${filter}" "${include_dir}" > "${out_lines}"
    local pipe_status=("${PIPESTATUS[@]}")
    set -e
    if [[ "${pipe_status[1]}" != "0" ]]; then
        echo "ERROR: filter helper failed for ${header}" >&2
        rm -f "${clang_stderr}"
        return 1
    fi
    # Fail-fast on clang parse error rather than silently consuming the
    # degraded AST that clang still emits. The prior behaviour (record the
    # header in non_self_contained_headers and keep going) made the manifest
    # a function of the parse environment — locally-clean parses on a host
    # with quickjs.h on the system path produced a smaller, "correct" manifest
    # than CI parses without quickjs.h, where clang fell back to placeholder
    # types (int for std::vector<std::string>) and emitted ghost duplicate
    # symbols. See scripts/test_emit_manifest_fail_fast.sh for the regression
    # TC; pre-push Stage 1c gates against silent re-introduction.
    if [[ "${pipe_status[0]}" != "0" ]]; then
        # -H writes the include tree to the same stderr as parse errors;
        # strip those lines (leading "." dots) so the user sees only the
        # actual clang diagnostic, not 200 lines of include trace.
        grep -v -E '^\.+ ' "${clang_stderr}" >&2 || true
        rm -f "${clang_stderr}"
        echo "" >&2
        echo "ERROR: clang failed to parse standalone header: ${rel}" >&2
        echo "       The embed manifest requires every public header to be" >&2
        echo "       self-contained when compiled in isolation. Fix one of:" >&2
        echo "         1. Add the missing dependency to INCLUDE_ROOT_DEPENDENCIES" >&2
        echo "            in scripts/embed_manifest.py (the emitter is the" >&2
        echo "            source-repo tool, so reaching into a dependency's" >&2
        echo "            tree is allowed)" >&2
        echo "         2. Vendor the missing dep into embed/third_party/" >&2
        echo "            (only if it becomes part of the embed package)" >&2
        echo "         3. Make the header self-contained (forward-decl or" >&2
        echo "            move the include into the .cpp)" >&2
        return 1
    fi
    # Parse succeeded — check the -H trace for resolves that pollute the
    # manifest. clang's default search path includes /usr/local/include,
    # and a host with a stale `make install`'d SCE there will silently
    # resolve `#include "states/X.h"` (and friends) to
    # /usr/local/include/states/X.h when SCE_BASE_INCLUDE_DIRS is missing
    # `states`. That makes the local emit succeed on a packaging gap that
    # CI (clean ubuntu-latest, no /usr/local/include/SCE/) rejects. The
    # guard below makes local and CI agree: any include resolving under
    # /usr/local/include/ for an SCE-internal directory fails the parse
    # with the same fix-paths as a true clang parse error.
    if grep -qE '^\.+ /usr/local/include/' "${clang_stderr}"; then
        echo "ERROR: header ${rel} resolved through /usr/local/include/" >&2
        echo "       Your host has stale SCE/dependency headers at /usr/local/include," >&2
        echo "       which masks missing entries in SCE_BASE_INCLUDE_DIRS — the" >&2
        echo "       local emit succeeds via the system path fallback, then CI" >&2
        echo "       (no /usr/local/include/SCE/) fails the same parse. Resolve by:" >&2
        echo "         1. Adding the missing subdir to SCE_BASE_INCLUDE_DIRS in" >&2
        echo "            sce/sce_base_sources.cmake (so package_embed.sh ships it" >&2
        echo "            under embed/include/ and the include resolves locally), or" >&2
        echo "         2. sudo rm -rf the stale /usr/local/include/ SCE install" >&2
        echo "            (if you no longer need a system-wide build of SCE)." >&2
        echo "" >&2
        echo "       Offending include trace (from clang -H):" >&2
        grep -E '^\.+ /usr/local/include/' "${clang_stderr}" >&2
        rm -f "${clang_stderr}"
        return 1
    fi
    rm -f "${clang_stderr}"
}
export -f process_one

printf '%s\0' "${HEADERS[@]}" \
    | xargs -0 -n1 -P "${JOBS}" \
        bash -c 'process_one "$@"' _ \
            "${INCLUDE_DIR}" "${CLANG}" "${FILTER}" "${TMP_WORK_DIR}" \
            "${CLANG_FLAGS[@]}"

# Merge per-worker outputs in HEADERS order. The python merger below dedups
# and sorts anyway, so order is not load-bearing — but preserving it keeps
# the intermediate TMP_LINES diffable against the prior serial output.
for header in "${HEADERS[@]}"; do
    rel="${header#${INCLUDE_DIR}/}"
    key="${rel//\//__}"
    if [[ -s "${TMP_WORK_DIR}/${key}.jsonl" ]]; then
        cat "${TMP_WORK_DIR}/${key}.jsonl" >> "${TMP_LINES}"
    fi
done

# Collapse per-header lines into the final manifest with deterministic
# ordering; python handles unicode + sort_keys canonicalisation.
python3 - "${TMP_LINES}" "${MANIFEST}" "${EMBED_DIR}" "${CLANG}" << 'PY'
import json
import os
import subprocess
import sys

tmp_lines, manifest_path, embed_dir, clang_bin = sys.argv[1:5]

lines = []
with open(tmp_lines, encoding="utf-8") as fh:
    for line in fh:
        line = line.strip()
        if line:
            lines.append(line)

# Each line is already canonical JSON (sort_keys=True). String-level
# dedup + sort yields the same ordering as parse+sort-by-tuple but
# without relying on dict ordering.
unique_sorted = sorted(set(lines))
symbols = [json.loads(s) for s in unique_sorted]

# Always [] by construction: process_one fails-fast on any non-self-contained
# header, so emit only reaches this point when every header parsed cleanly.
# The field is kept in the manifest for sce-embed-manifest.v1 schema
# stability — consumers checking schema compliance would break if we
# removed the key, and the [] value is unambiguous.
parse_errors = []

# embed_version: reuse embed/VERSION.txt if packaged, else fall back to "unknown".
version_path = os.path.join(embed_dir, "VERSION.txt")
embed_version = "unknown"
if os.path.exists(version_path):
    with open(version_path, encoding="utf-8") as fh:
        embed_version = fh.read().strip() or "unknown"

# clang_version: include the compiler identity so consumers can tell whether
# a manifest diff reflects API drift or a toolchain upgrade.
try:
    cv = subprocess.run(
        [clang_bin, "--version"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.splitlines()[0].strip()
except Exception:
    cv = "unknown"

manifest = {
    "schema": "sce-embed-manifest.v1",
    "embed_version": embed_version,
    "clang_version": cv,
    "symbol_count": len(symbols),
    "non_self_contained_headers": parse_errors,
    "symbols": symbols,
}

with open(manifest_path, "w", encoding="utf-8") as fh:
    json.dump(manifest, fh, indent=2, sort_keys=True, ensure_ascii=False)
    fh.write("\n")

print(f"Wrote {manifest_path} ({len(symbols)} symbols, "
      "all headers self-contained)")
PY

# What this manifest was made from, beside it: what a commit is checked against
# and what a landing compares before it scans (scripts/embed_manifest.py,
# scripts/gates/embed-manifest-stamp.sh, scripts/regen_all_committed_trees.sh).
# It names the files of this source tree, so it is refused for a package whose
# headers are not this tree's. It is written whole and then given its name, so a
# failure here leaves no part of one.
python3 "${SCRIPT_DIR}/embed_manifest.py" stamp "${EMBED_DIR}" --jobs "${JOBS}" \
    > "${EMBED_DIR}/MANIFEST.inputs.new"
mv "${EMBED_DIR}/MANIFEST.inputs.new" "${EMBED_DIR}/MANIFEST.inputs"
echo "Wrote ${EMBED_DIR}/MANIFEST.inputs"
