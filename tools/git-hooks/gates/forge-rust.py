# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `forge-rust`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
{
    "workflows": ["forge-conformance.yml"],
    "runner_workflow": True,
    # The runs of the door of host handles `tests/forge_link_events.rs` holds
    # its trace to, and the run of a link table `tests/forge_link_dials.rs`
    # holds its own to, are read from docs/formal/traces at test time.
    # What holds the session pool's loom models to have run
    # (`sce_gate_module_tests_passed`), which the gate script sources.
    # The reader of the numerical reference that a test of
    # `sce-rust-generator-judged` shares with the generator's own, by its path.
    "extra": ["backends/rust/**", "tools/ci-images/host/**", "docs/formal/traces/**",
              "scripts/lib/module_tests.sh",
              "sce-build/tests/common/message_codec.rs"],
    # The host image (ADR 0145, family `host`): the toolchains of the arm and
    # the packages the generator links against, the same wherever the gate
    # runs. The runner pulls the image its Containerfile's digest names and
    # runs `scripts/gate forge-rust` inside it, the generator build among its
    # deps ("Gates that run in an image" in tools/git-hooks/gate_registry.py).
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    "deps": ["codegen-build"],
    # Warm reads as 0; the release profile it needs is a separate build
    # tree from every other gate, so a cold run pays that once.
    "ci_only": "96s, a release build of the Rust forge arm, and about "
               "three minutes more for the queue runtime, the Rust "
               "runtime's bounded inbox queue and the session pool under loom, "
               "Miri and ThreadSanitizer. Its siblings are already in CI "
               "for the same reason and they share one workflow, "
               "forge-conformance.yml.",
    "cost_s": 280,
    "summary": "Rust forge conformance (numerical + codec round-trips, release)",
    "cache": False,
    "no_cache_reason": "samples thread interleavings: its stress runs record "
                       "the histories the scheduler happened to produce and "
                       "ThreadSanitizer reports only the races it saw, so a "
                       "pass is one draw and keeping it would stop the drawing",
    "inputs": None,
    "commits": [],
    "peak_gb": 5,
    "parallelism": PARALLELISM_COMPILE,
}
