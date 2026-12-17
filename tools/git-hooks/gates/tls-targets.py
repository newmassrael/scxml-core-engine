# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `tls-targets`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The TLS crates built for Android, iOS, macOS on Apple silicon and Windows
# with MSVC (docs/adr/0079, the amendments of 2026-12-18): rustls on the
# default provider, whose AWS-LC each target's C compiler builds, the Mesh's
# TLS and bindings, the relay's client, the server's HTTP transport, and the C
# ABI library of a device or the relay's program. scripts/lib/tls_targets.sh
# says what is built; `tls-musl` builds the same for musl in the host image.
#
# ⚠ `cost_s` is an ESTIMATE, absent from COST_MEASURED: the lane has no run.
# A target's cold build is AWS-LC, the generator the Mesh's build script
# compiles and runs on the host, and the crates above it; the jobs run side by
# side. Time a run of the lane and date it here.
{
    "workflows": ["tls-targets.yml"],
    # Not delegated: the workflow runs the gate's script itself, one target a
    # job, not through `scripts/gate`, as windows-msvc's lane does: the runner
    # opens with this file's self-test, which is held on the Linux lanes, and
    # on a macOS or Windows runner it would be a second, unrelated verdict
    # ahead of the one this lane exists for.
    "ci_only": "a macOS host with Xcode and the Android NDK, and a Windows "
               "host with MSVC and vcpkg, which no push host is, and minutes "
               "long, estimated rather than measured. tls-targets.yml runs it "
               "on hosted runners, one target a job.",
    "cost_s": 900,
    "summary": "TLS crates for Android, iOS, macOS and Windows on hosted runners",
    # Off the fleet, so even a full fleet run (`--all --landing`) leaves it to
    # the hosted lane (see "Where a gate can run"). Its verdicts are Xcode's,
    # the NDK's clang on macOS and MSVC's; every build machine is the Linux
    # platform bx.toml declares. When bx.toml declares such a platform this
    # attribute names it.
    "platform": "github-hosted-macos-15-and-windows-2022",
    "platform_reason": "the verdict is the target's own compiler: Xcode and "
                       "the Android NDK on the hosted macos-15 image, MSVC "
                       "with vcpkg's libxml2 on the hosted windows-2022 "
                       "image; every build machine is the Linux platform "
                       "bx.toml declares",
    "cache": False,
    "no_cache_reason": "host compilers no declaration pins: the verdict is "
                       "Xcode's, the NDK's and MSVC's as the hosted images "
                       "carry them, and vcpkg's libxml2 at the version its "
                       "checkout holds",
    # What the builds read, which the workflow's `paths:` lists, as
    # `ci-only-coverage` holds.
    "extra": ["backends/rust/**", "Cargo.toml", "Cargo.lock", ".cargo/**",
              "sce-build/**", "sce-codegen-build/**", "sce-revision/**",
              "tools/codegen/**", "stdlib/**", "schemas/**", "apis/**",
              "scripts/lib/tls_targets.sh"],
    "inputs": None,
    "commits": [],
    "peak_gb": 5,
    "parallelism": PARALLELISM_COMPILE,
}
