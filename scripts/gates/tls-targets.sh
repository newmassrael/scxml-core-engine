#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: tls-targets.yml
#
# The TLS crates built for a device's or a server's target that no build
# machine is (docs/adr/0079, the amendments of 2026-12-18): Android and iOS,
# macOS on Apple silicon, and Windows with MSVC. What is built and how each
# target's compiler is found is scripts/lib/tls_targets.sh, which `tls-musl`
# shares.
#
# Usage: scripts/gates/tls-targets.sh <target>, one of
#   aarch64-linux-android   on macOS or Linux, with the NDK ANDROID_NDK_HOME names
#   aarch64-apple-ios       on macOS, with Xcode
#   aarch64-apple-darwin    on macOS, with Xcode
#   x86_64-pc-windows-msvc  on Windows under Git Bash, with MSVC and vcpkg's
#                           libxml2 for the triplet SCE_VCPKG_TRIPLET names
# tls-targets.yml runs it once a target, each on a hosted runner of its host. A
# host that lacks what the target needs ends it as "could not run" (exit 3).

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
source "$SCE_REPO_ROOT/scripts/lib/tls_targets.sh"

target="${1:-}"
case " $SCE_TLS_HOSTED_TARGETS " in
    *" $target "*) ;;
    *) sce_gate_cannot_run "name the target to build, one of: $SCE_TLS_HOSTED_TARGETS (got '$target')" ;;
esac

sce_tls_targets_build "$target"
