#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: embed-vendor-smoke.yml
#
# embed/MANIFEST.json was emitted from the inputs it is committed with.
#
# The manifest is clang's reading of the public headers, so whether its
# content is right costs a package and a parse of every header, which
# `embed-vendor` does in CI. Whether it was emitted again after an input
# moved costs nothing of the kind: its stamp, embed/MANIFEST.inputs, records
# the git object id of each input and the SHA-256 of the manifest they gave,
# and those of the tree this gate runs in are compared with it. The scans of
# each header the stamp records too, what one read and what it gave, are the
# regeneration's to compare: this gate has no clang. The pre-commit hook runs
# the same comparison over the index, so this is the backstop for a commit made
# with the hook skipped.
#
# The working tree and no commit: a gate judges the checkout it runs in, which
# the push hook, a landing and a lane each hold at the commit they judge, and
# a verdict that reads no commit is kept for as long as the files it read
# stand (the gate's entry says which those are).
#
# The inputs and the comparison are scripts/embed_manifest.py's.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

python3 scripts/embed_manifest.py check --tree \
    || sce_gate_fail "embed manifest stamp: inputs moved without a regeneration"
