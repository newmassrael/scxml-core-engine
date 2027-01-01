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
# program that puts the headers into the package. It also makes the manifest of
# what the scans gave. This script is the scan: clang and the filter, header by
# header, as many at once as the run may use cores.
#
# Every header is scanned unless the caller hands over a plan (--planned), which
# names the headers that read something no recorded scan read, and what the
# others are proved to give (docs/adr/0097, the amendment of 2026-12-25). The
# regeneration does; whatever judges the committed manifest does not.
#
# Usage:
#   scripts/emit_embed_manifest.sh [-d EMBED_DIR] [--planned WORK]
#   EMBED_DIR defaults to ./embed/ relative to the repo root. WORK is the
#   directory `scripts/embed_manifest.py plan EMBED_DIR WORK` wrote.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCE_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
EMBED_DIR="${SCE_ROOT}/embed"
WORK_DIR=""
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
        --planned)
            WORK_DIR="$2"
            shift 2
            ;;
        -h|--help)
            echo "Usage: $0 [-d EMBED_DIR] [--planned WORK]"
            echo "  -d DIR          Embed package root (default: ./embed/)"
            echo "  --planned WORK  Scan only the headers planned in WORK"
            echo "                  (scripts/embed_manifest.py plan; default: all)"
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
FILTER="${SCRIPT_DIR}/_embed_manifest_filter.py"

if [[ ! -f "${FILTER}" ]]; then
    echo "ERROR: filter helper ${FILTER} missing." >&2
    exit 1
fi

# The flags clang reads a header with, as scripts/embed_manifest.py names them,
# the one place that does: what it says clang reads (the stamp) and what clang
# is given here cannot come apart. Read into a variable first: a process
# substitution's failure is lost, and an empty list would reach clang as no -I
# at all.
#
# The flags hold the include directories: the package's own, and the trees of
# the dependencies a public header includes and the package does not carry,
# since the consumer provides each (quickjs for scripting/JSEngine.h,
# cpp-httplib for events/HttpResponseUtils.h). This emitter is a tool of the
# source repository, so reaching into those trees is deliberate. Asking for
# them here, once and before any header, is what fails where the store holds no
# tree and may not download one (SCE_THIRD_PARTY_OFFLINE), with the command
# that populates it.
CLANG_FLAGS_TEXT="$(python3 "${SCRIPT_DIR}/embed_manifest.py" clang-flags "${EMBED_DIR}")"
mapfile -t CLANG_FLAGS <<< "${CLANG_FLAGS_TEXT}"

# The headers that are C11's alone, and the flags clang reads those with, from
# the same place. Exported, since each worker below is a shell of its own.
C11_HEADERS_TEXT="$(python3 "${SCRIPT_DIR}/embed_manifest.py" c11-headers)"
C11_FLAGS_TEXT="$(python3 "${SCRIPT_DIR}/embed_manifest.py" clang-flags --c11 "${EMBED_DIR}")"
export C11_HEADERS_TEXT C11_FLAGS_TEXT

# As many headers at once as this run may use of the machine: the cores a bx
# action was granted, and otherwise what the machine has free
# (scripts/lib/sce_build_jobs.sh). A header takes one core and up to half a
# gigabyte, clang writing the dump and the filter reading it one declaration at
# a time; while the filter held a dump whole, the largest took 3 GB, and a
# number fixed low was what kept a machine from running out.
JOBS="${JOBS:-$(sce_build_jobs_value)}"

# The plan: the headers to scan, one path below include/ to a line. Without one
# from the caller, every header is planned for.
if [[ -z "${WORK_DIR}" ]]; then
    WORK_DIR="$(mktemp -d --suffix=.embed-manifest)"
    trap 'rm -rf "${WORK_DIR}"' EXIT
    python3 "${SCRIPT_DIR}/embed_manifest.py" plan "${EMBED_DIR}" "${WORK_DIR}" \
        --jobs "${JOBS}" --every-header
elif [[ ! -f "${WORK_DIR}/scan" ]]; then
    echo "ERROR: ${WORK_DIR} holds no plan. scripts/embed_manifest.py plan writes one." >&2
    exit 1
fi
mapfile -t HEADERS < "${WORK_DIR}/scan"

echo "Scanning ${#HEADERS[@]} header(s) with ${CLANG} (JOBS=${JOBS})..."

# Each header is parsed standalone (one TU per header) and must compile
# cleanly — see process_one's fail-fast block below. Aborting on clang
# parse error keeps the manifest a pure function of the source headers
# rather than the parse environment's system include path.
#
# Workers write what each header gave into WORK_DIR/gave, a file for each, so
# xargs -P >1 has no shared-file race and nothing depends on which ends first:
# `embed_manifest.py write` takes the files of the headers planned for, sorts
# their lines, and refuses a header whose file is not there.
#
# Its arguments and the two C11 texts exported above are everything it reads: xargs starts a fresh `bash -c` for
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
    local rel="${!#}"
    # A C11 header is read as C11, and its scan records the declarations of
    # the C11 headers alone (C11_HEADERS in scripts/embed_manifest.py).
    local only=()
    if grep -qxF -- "${rel}" <<< "${C11_HEADERS_TEXT}"; then
        mapfile -t clang_flags <<< "${C11_FLAGS_TEXT}"
        mapfile -t only <<< "${C11_HEADERS_TEXT}"
    fi

    local header="${include_dir}/${rel}"
    local out_lines="${work_dir}/gave/${rel}.jsonl"
    local clang_stderr
    clang_stderr="$(mktemp)"
    mkdir -p "${out_lines%/*}"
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
        | python3 "${filter}" "${include_dir}" ${only[@]+"${only[@]}"} > "${out_lines}"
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

if (( ${#HEADERS[@]} > 0 )); then
    printf '%s\0' "${HEADERS[@]}" \
        | xargs -0 -n1 -P "${JOBS}" \
            bash -c 'process_one "$@"' _ \
                "${INCLUDE_DIR}" "${CLANG}" "${FILTER}" "${WORK_DIR}" \
                "${CLANG_FLAGS[@]}"
fi

# The manifest, and beside it the stamp of what it was made from: what a commit
# is checked against, and what the next plan compares (scripts/embed_manifest.py,
# scripts/gates/embed-manifest-stamp.sh, scripts/regen_all_committed_trees.sh).
python3 "${SCRIPT_DIR}/embed_manifest.py" write "${EMBED_DIR}" "${WORK_DIR}"
