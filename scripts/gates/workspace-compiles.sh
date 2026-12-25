#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: none
#
# Every target of every member of the workspace compiles. The registry entry
# says why the landing queue judges it, and docs/adr/0196 what it replaced: a
# compile each session ran on its own branch before it submitted.
#
# It is the compile alone. The lint of the same targets is the gate `clippy`,
# which hosted CI audits after landing, and both take their features from
# scripts/lib/workspace_features.sh, which says what each is for. A rustc
# warning fails it as it fails every build of a gate
# (scripts/lib/rust_warnings.sh, which lib.sh sources).

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$SCE_REPO_ROOT/scripts/lib/workspace_features.sh"

sce_gate_tested -- cargo check --workspace --all-targets --features "$SCE_WORKSPACE_FEATURES" \
    || sce_gate_fail "cargo check --workspace --all-targets --features $SCE_WORKSPACE_FEATURES"
