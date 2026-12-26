#!/bin/bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Write the Go integration machines the tests of this module compile: the
# trees go-integration and go-static-datamodel
# (tools/codegen/trees/go-integration.toml, go-static-datamodel.toml), which
# name every document, flag and package. They are not committed
# (docs/adr/0097, the amendment of 2026-12-17): `go generate ./integration`
# runs this script (the directive in doc.go), the w3c-go gate runs it before
# `go test ./...`, and a Go mutation round runs it before it compiles.
#
#   backends/go/tests/integration/generate.sh
#
# SCE_CODEGEN names the generator to run when the caller holds one; otherwise
# the checkout's own is resolved, and built when it is missing or stale.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../../../.." && pwd)"
source "$REPO_ROOT/scripts/lib/sce_build_jobs.sh"
source "$REPO_ROOT/scripts/lib/sce_codegen.sh"

if [[ -z "${SCE_CODEGEN:-}" ]]; then
    SCE_CODEGEN="$(sce_codegen_require "$REPO_ROOT")"
fi

# `--replace` removes a machine a tree no longer writes and leaves every file
# written by hand beside the machines where it is.
for tree in go-integration go-static-datamodel; do
    "$SCE_CODEGEN" --workspace-root "$REPO_ROOT" \
        materialize "$tree" --into "$REPO_ROOT" --replace \
        --jobs "$(sce_build_jobs_value)" >/dev/null
done

echo "Wrote the trees go-integration and go-static-datamodel under $SCRIPT_DIR"
