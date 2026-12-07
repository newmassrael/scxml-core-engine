#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# run.sh -- Build and test the consumer crate whose statechart calls a seam of
# its own, generated through sce-codegen-build with the generator given.
#
# Run by `scripts/gate install-consumer`, after it built `sce-codegen`. The C11
# side of the same seam is the probe `seam` of tests/install_tree_consumer,
# which builds against the installed SCE.
#
# Usage: run.sh <sce-codegen> <target dir>

set -euo pipefail

if [[ $# -ne 2 ]]; then
    echo "usage: $0 <sce-codegen> <target dir>" >&2
    exit 2
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Cargo runs a build script in its package's directory, so a generator named
# by a relative path is made absolute here; a bare name is found on PATH.
case "$1" in
    /*) GENERATOR="$1" ;;
    */*) GENERATOR="$PWD/$1" ;;
    *) GENERATOR="$1" ;;
esac

echo "[seam-consumer] generator : ${GENERATOR}"
echo "[seam-consumer] target    : $2"

SCE_CODEGEN="${GENERATOR}" cargo test \
    --manifest-path "${SCRIPT_DIR}/Cargo.toml" \
    --target-dir "$2"

echo "[seam-consumer] PASS"
