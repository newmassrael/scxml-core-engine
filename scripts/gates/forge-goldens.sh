#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: none
#
# The goldens of tests/forge/expected are what the generator writes: the
# test the bx action `regen-forge-goldens` runs with `UPDATE_GOLDEN` set
# (scripts/regen_all_committed_trees.sh, `step_forge_goldens`), run here
# without it, so that a golden the generator no longer writes fails the
# gate. The registry entry says why the landing queue judges it.
#
# The test compares text and compiles none of it, so it asks for no compiler of
# a target language and skips nothing. That the generated code compiles, and
# keeps its lints, is what `forge_conformance` of sce-build judges, in the
# workspace suite on hosted CI (docs/adr/0196, the amendment of 2026-12-28).
#
# In the profile `dev`, where the workspace's tests are in `test`: the whole
# test asks for less of the generator's time than optimising it takes
# (docs/adr/0196, the amendment on the profile of the goldens). The action's
# step names the same profile, and the registry's self-test holds the two
# together.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

sce_gate_run_suite "the forge goldens" \
    cargo test --profile dev -p sce-forge-goldens --test forge_goldens
