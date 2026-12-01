#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: license-verify.yml
#
# Drift guard for `sce/sce_licenses.cmake`, the SSOT both distribution
# channels read: the find_package install rules and `scripts/package_embed.sh`.
# It holds the SSOT against third_party/dependencies.json and the trees it
# names (docs/adr/0176): a dependency added to the record without the SSOT
# shipping its licence files, a licence file the record lists that its tree
# does not hold or one the tree holds that the record does not list, an
# upstream upgrade that moves an embedded copyright notice out of the
# registered pattern, and SSOT entries naming files or dependencies that
# are gone.
#
# There was no local mirror of this until the registry started asking which
# workflows lack one. The verdict is a compliance verdict — an AGPL-3.0 section 4
# or MIT section 1 violation ships in a release tarball — and it was reachable
# only after a push, on a check that then needed nothing but bash, grep,
# find and sed and took three hundredths of a second. It now reads the record
# with python3 and each tree through cmake's script mode, from the store.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

./scripts/verify_licenses.sh \
    || sce_gate_fail "license SSOT drift — sce/sce_licenses.cmake no longer describes what the record ships"
