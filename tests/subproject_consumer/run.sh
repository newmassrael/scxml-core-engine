#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# run.sh — Build a project that adds SCE with add_subdirectory, and run it.
#
# Run by `scripts/gate install-consumer` (install-consumer.yml in CI):
#   1. configure the project beside this script (CMakeLists.txt) with the SCE
#      checkout as its subdirectory, with the options of a project that
#      reported it could not: Debug, no tests, no examples, no HTTP, no script
#      engine, the reference host's COSE operations required
#   2. build its one program, which links SCE::host_cose,
#      SCE::sce_forge_runtime and sce_base and compiles a machine generated in
#      the project's own directory
#   3. run it
#
# The project's build directory is named as no build directory of SCE's own
# may be (`build`, `build_*`): SCE's rules for its own build directory are not
# a project's that builds SCE as a subproject.
#
# A step that fails prints its own output, so the cause is in the log; a
# passing step stays quiet.
#
# Usage: run.sh <sce_source_dir> <sce-codegen>

set -euo pipefail

if [[ $# -ne 2 ]]; then
    echo "usage: $0 <sce_source_dir> <sce-codegen>" >&2
    exit 2
fi

SOURCE_DIR="$1"
CODEGEN="$2"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

WORK="$(mktemp -d -t sce-subproject-consumer.XXXXXX)"
trap 'rm -rf "${WORK}"' EXIT
BUILD_DIR="${WORK}/consumer"

echo "[subproject-consumer] source : ${SOURCE_DIR}"
echo "[subproject-consumer] build  : ${BUILD_DIR}"

# Run a command with its output captured in $1, and print that output when
# the command fails. `set -e` would otherwise end the script with nothing but
# the exit status to read.
run_logged() {
    local log="$1"
    shift
    if ! "$@" >"${log}" 2>&1; then
        echo "[subproject-consumer] FAILED: $*" >&2
        tail -n 80 "${log}" >&2
        return 1
    fi
}

GENERATOR=()
command -v ninja >/dev/null 2>&1 && GENERATOR=(-G Ninja)

run_logged "${WORK}/configure.log" \
    cmake -S "${SCRIPT_DIR}" -B "${BUILD_DIR}" ${GENERATOR+"${GENERATOR[@]}"} \
        -DCMAKE_BUILD_TYPE=Debug \
        -DSCE_SUBPROJECT_SOURCE_DIR="${SOURCE_DIR}" \
        -DSCE_CODEGEN="${CODEGEN}" \
        -DBUILD_TESTS=OFF -DBUILD_EXAMPLES=OFF \
        -DSCE_ENABLE_HTTP=OFF -DSCE_ENABLE_QUICKJS=OFF -DSCE_ENABLE_LUA=OFF \
        -DSCE_HOST_COSE=ON \
        -Wno-dev
run_logged "${WORK}/build.log" \
    cmake --build "${BUILD_DIR}" --target sce_subproject_probe
"${BUILD_DIR}/sce_subproject_probe"

echo "[subproject-consumer] PASS"
