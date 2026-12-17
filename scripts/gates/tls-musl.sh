#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: tls-targets.yml
#
# The TLS crates built for x86_64-unknown-linux-musl, the target the relay's
# program is deployed as (docs/SCE_RELAY_DEPLOY.md, section 1; docs/adr/0079,
# the amendments of 2026-12-18), with musl-gcc for AWS-LC. It runs in the host
# image, which carries musl-gcc, and on the Rust release the runner mounts there,
# which carries the target's standard library (`[platform.linux.tools.rust]` of
# bx.toml). What is built is scripts/lib/tls_targets.sh, which `tls-targets`
# shares.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$SCE_REPO_ROOT/scripts/lib/tls_targets.sh"

sce_tls_targets_build x86_64-unknown-linux-musl
