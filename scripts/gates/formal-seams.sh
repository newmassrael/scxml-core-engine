#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: formal-seams.yml
#
# The bodies of the seams under Kani, as docs/formal/seams.json declares them
# (docs/adr/0170, D4 to D6): each body read against the condition that makes its
# bounded proof complete, its init and each operation proved by the harness
# written from the seam's contracts, every cover reached, and each change of it
# that breaks what a user relies on refused.
#
# The judge is `sce-codegen formal seams` (docs/adr/0146), the command a
# consumer runs on its own manifest. Its own checks are its unit tests, which the
# Rust lanes run.
#
# Runs in the host image. The Rust release Kani runs on, a dated nightly, is the
# machine's, under ~/.local/rust, which scripts/gate mounts into the image
# (bx.toml declares it for the build machines as `rust-kani`; a lane installs it
# with `scripts/install_rust.sh --declared`). Kani is fetched by
# `sce-codegen formal install --tool kani` below and admitted by its digest, or
# found in the image's home; the judge itself never fetches. Without either the
# judge exits 15 (`formal/tool-unavailable`), no verdict about the bodies.
#
# A body whose every verdict held is kept in the discharge cache under the
# image's home and is not proved again while what it reads is the same; each
# mutant is judged on every run.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

# `target/debug/sce-codegen` is built by `codegen-build`, which the registry
# names as this gate's dependency.
install=0
target/debug/sce-codegen formal install --tool kani || install=$?
case "$install" in
    0) ;;
    15) sce_gate_cannot_run "the pinned Kani could not be fetched or admitted" ;;
    *) sce_gate_fail "sce-codegen formal install --tool kani ended $install" ;;
esac

status=0
target/debug/sce-codegen formal seams --manifest docs/formal/seams.json || status=$?
case "$status" in
    0) ;;
    15) sce_gate_cannot_run "no Kani, or not the Rust release it runs on: scripts/install_rust.sh --declared" ;;
    *) sce_gate_fail "a body of a seam is not as docs/formal/seams.json declares it" ;;
esac
