#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: crate-layers.yml
#
# No layer of the generator names a layer above it once the two are apart
# (docs/adr/0245).
#
# `tools/crate-layers/layers.toml` says which crate each module of sce-build
# goes to, and `tools/crate-layers/crate_layers.py` reads the sources and holds
# them to it. It refuses a reference from below into a crate marked `closed`, a
# module no crate is named for, and an entry whose module is gone. The
# references that remain into the crates not yet closed are counted and refuse
# nothing.
#
# The reader is judged first, on a small crate whose answer is written beside
# it: a reader that saw no reference at all would find every tree in order.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

python3 tools/crate-layers/crate_layers.py --self-test \
    || sce_gate_fail "the reader of the crate layers does not answer its own cases"

python3 tools/crate-layers/crate_layers.py \
    || sce_gate_fail "the modules of sce-build do not keep to tools/crate-layers/layers.toml (docs/adr/0245): each line above names a file and what to do"

sce_gate_step "the layers of the generator hold"
