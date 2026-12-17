# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `tls-musl`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The TLS crates built for x86_64-unknown-linux-musl, the target the relay's
# program is deployed as (docs/SCE_RELAY_DEPLOY.md, section 1; docs/adr/0079,
# the amendments of 2026-12-18), with musl-gcc for AWS-LC, and the program
# itself linked. scripts/lib/tls_targets.sh says what is built; `tls-targets`
# builds the same for the targets no build machine is.
#
# ⚠ `cost_s` is an ESTIMATE, absent from COST_MEASURED: the gate has no run.
# A cold build is AWS-LC for musl, the generator the Mesh's build script
# compiles and runs, and the crates above it. Time `scripts/gate tls-musl` on
# a build host and date it here.
{
    "workflows": ["tls-targets.yml"],
    "runner_workflow": True,
    "ci_only": "minutes long, estimated rather than measured: a build for a "
               "target no other gate builds for, so nothing it compiles is "
               "shared with the push's other gates. tls-targets.yml runs it.",
    "cost_s": 600,
    "summary": "TLS crates and the relay's program for x86_64 Linux with musl",
    # It runs in the host image wherever it runs (ADR 0145), which carries
    # musl-gcc, and the libxml2 and libclang of the generator the Mesh's build
    # script runs, on the release the runner mounts there, which carries the
    # musl target's standard library (`[platform.linux.tools.rust]` of
    # bx.toml). A machine takes its unit only where docker runs (`needs`).
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # What the builds read, which the workflow's `paths:` lists, as
    # `ci-only-coverage` holds.
    "extra": ["backends/rust/**", "Cargo.toml", "Cargo.lock", ".cargo/**",
              "sce-build/**", "sce-codegen-build/**", "sce-revision/**",
              "tools/codegen/**", "stdlib/**", "schemas/**", "apis/**",
              "scripts/lib/tls_targets.sh"],
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    "peak_gb": 5,
    "parallelism": PARALLELISM_COMPILE,
}
