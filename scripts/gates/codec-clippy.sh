#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: sce-forge-codec-clippy.yml
#
# Clippy over the SCE-generated Rust codecs, with `alloc` on — the consumer's
# build configuration, which exercises the owned projection as well as the
# borrowed one.
#
# The workspace clippy gate cannot reach these. `cargo metadata` lists eight
# packages and no codec crate among them: the generated codecs are committed
# golden text under `tests/forge/expected/`, so `cargo clippy --workspace`
# lints the generator and never its output. That is the rustc-green /
# consumer-clippy-red gap, and until this gate existed the only thing standing
# in it was a CI workflow — which a developer sees after the push that
# introduced the regression, not before.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

part_codecs() {
    ./scripts/check_clippy_codec.sh \
        || sce_gate_fail "generated codecs are not clippy-clean with alloc on — fix the codec template, not the golden"
}

# The views (`generate --views`, docs/adr/0049) are a family of their own.
part_views() {
    ./scripts/check_clippy_codec.sh tests/forge/expected/views \
        || sce_gate_fail "generated codec views are not clippy-clean with alloc on — fix the codec template, not the golden"
}

sce_gate_parts codecs views
