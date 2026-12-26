#!/bin/bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
#
# RFC variant-default-uniformity (go half) — write the codec packages the
# round-trip tests import: the 3 default-marker fixtures the round-trip
# property test (default_round_trip_test.go) reads, and the two codecs the
# optional-field test (optional_field_test.go) reads. They live outside the
# numerical-conformance manifest because their purpose is contract testing
# (Default emission), not oracle comparison.
#
# The packages are the tree go-round-trip (tools/codegen/trees/go-round-trip.toml),
# which names the fixtures and the module prefix, so this script is that tree's
# materialization and nothing else. They are not committed (docs/adr/0097, the
# amendment of 2026-12-17): `go generate ./round_trip/` runs this script (the
# directive in doc.go), and the lane runs it before `go test ./round_trip/`
# (scripts/gates/forge-go.sh), as the conformance harness beside it is written.
#
#   backends/go/forge-runtime/round_trip/generate.sh

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
source "$REPO_ROOT/scripts/lib/sce_build_jobs.sh"
source "$REPO_ROOT/scripts/lib/sce_codegen.sh"

SCE_CODEGEN="$(sce_codegen_require "$REPO_ROOT")"

# `--replace` removes a package the tree no longer writes and leaves every
# file written by hand under round_trip/ where it is.
"$SCE_CODEGEN" --workspace-root "$REPO_ROOT" \
    materialize go-round-trip --into "$REPO_ROOT" --replace \
    --jobs "$(sce_build_jobs_value)" >/dev/null

echo "Wrote the tree go-round-trip under $SCRIPT_DIR/generated"
(cd "$REPO_ROOT/backends/go/forge-runtime" && go build ./round_trip/...)
echo "go build ./round_trip/... OK"
