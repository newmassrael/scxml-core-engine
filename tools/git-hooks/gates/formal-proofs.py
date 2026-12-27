# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `formal-proofs`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The proofs of the host core under Verus, as docs/formal/proofs.json declares them
# (docs/adr/0115, D13).
#
# `ci_only`: the push set runs on a developer's machine, which need not carry Verus
# and the Rust release it runs on (bx.toml declares both for the build machines).
{
    "workflows": ["formal-proofs.yml"],
    "runner_workflow": True,
    # The judge is `target/debug/sce-codegen formal` (docs/adr/0146).
    "deps": ["codegen-build"],
    # Runs in the host image (tools/ci-images/host, docs/adr/0145): the JDK TLC
    # runs on, libxml2 the generator builds with, and curl and unzip, which
    # `sce-codegen formal install` fetches and unpacks the pinned tool with.
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    "extra": ["docs/formal/proofs.json", "sce-build/crates/formal/**", "sce-build/crates/facade/formal/**",
              "tools/formal/**",
              "backends/rust/mesh/src/https/**", "backends/rust/mesh/src/outbound.rs",
              "backends/rust/mesh/src/outbound/**", "backends/rust/runtime/src/inbox.rs",
              "backends/rust/runtime/src/inbox/**", "backends/rust/session-store/src/rules.rs",
              "backends/rust/session-store/src/rules/**", "backends/rust/mesh/src/pool.rs",
              "backends/rust/mesh/src/pool/**",
              "backends/rust/mesh/src/values.rs",
              "backends/rust/mesh/src/values/**",
              "backends/rust/portable-bytes/src/compare.rs",
              "backends/rust/portable-bytes/src/compare/**",
              "backends/rust/decimal/src/**",
              "backends/rust/view-reference/src/lib.rs",
              "backends/rust/view-reference/src/lifted.rs",
              "backends/rust/view-reference/src/page.rs",
              "backends/rust/forge-runtime/src/graph.rs",
              "backends/rust/forge-runtime/src/graph/**",
              "backends/rust/forge-runtime/src/view_maintenance.rs",
              "backends/rust/forge-runtime/src/view_maintenance/ranked.rs",
              "backends/rust/formal-spec/**"],
    "ci_only": "22s measured 2026-11-23 on a host that has Verus, and the push set runs "
               "on a developer's machine, which need not carry it or the Rust release it "
               "runs on. formal-proofs.yml runs it on every change to a proved file or its "
               "judge, and bx.toml declares both tools for the build machines.",
    "cost_s": 22,
    "summary": "Verus proofs of the host core, with each break of it refused",
    # Verus answers one way for one input: the file, the manifest and the pinned tool.
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    "peak_gb": 2,
    "parallelism": PARALLELISM_SCRIPT,
}
