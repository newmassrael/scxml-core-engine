# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `formal-seams`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The bodies of the seams under Kani, as docs/formal/seams.json declares them
# (docs/adr/0170, D4 to D6), and the body of a pure seam under Verus beside it
# (docs/adr/0170, the amendment in order step 7).
#
# `ci_only`: the push set runs on a developer's machine, which need not carry
# Kani, Verus and the releases they run on (bx.toml declares them for the build
# machines), and one run is the better part of half an hour.
{
    "workflows": ["formal-seams.yml"],
    "runner_workflow": True,
    # The judge is `target/debug/sce-codegen formal` (docs/adr/0146).
    "deps": ["codegen-build"],
    # Runs in the host image (tools/ci-images/host, docs/adr/0145): libxml2 the
    # generator builds with, and curl and tar, which `sce-codegen formal install`
    # fetches and unpacks the pinned tool with.
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # What a verdict reads: the manifest; the judge, its pins and the generator
    # of the harness, of the specification, of the contracts both are written
    # from and of the seam's interface; the seam documents and the
    # enumerations they import; and the crates of the bodies with what they
    # depend on. The self-test holds every seam, body and crate the manifest
    # declares to these globs (`formal-seams-sees-every-implementation`).
    "extra": ["docs/formal/seams.json", "sce-build/src/formal/**",
              "sce-build/src/forge/generator/seam_harness.rs",
              "sce-build/src/forge/generator/seam_interface.rs",
              # The reading of a world call the harness shares with the
              # simulated world (docs/adr/0178, D6).
              "sce-build/src/forge/generator/seam_world.rs",
              "sce-build/src/forge/generator/seam_contract.rs",
              "sce-build/src/forge/generator/seam_verus.rs",
              "tools/codegen/templates/forge/rust/seam.rs.jinja2",
              "tools/codegen/templates/forge/rust/seam_harness.rs.jinja2",
              "tools/codegen/templates/forge/rust/seam_verus.rs.jinja2",
              "stdlib/link/**", "stdlib/seam/**",
              "backends/rust/link-runtime/**", "backends/rust/portable-bytes/**",
              "backends/rust/contract-observer/**",
              "backends/rust/seam-conformance/**"],
    "ci_only": "Each body is proved by Kani, and each of its mutants refused, one "
               "process at a time: 1400s for the three bodies of link_tx and their "
               "four mutants, measured 2026-12-02 on a build machine with Kani, which "
               "the push set's machine need not carry, nor the Verus a pure seam's "
               "body is specified with. formal-seams.yml runs it on "
               "every change to a body, a seam or its judge.",
    # Not timed as a gate yet: the judge alone took 1400s on a build machine
    # (2026-12-02), one core busy, beside the generator's build of
    # `codegen-build`. Its first run reads it (UNMEASURED_COST_CEILING in
    # gate_registry.py).
    "cost_s": 1400,
    "summary": "bodies of the seams under Kani and pure ones under Verus, each break refused",
    # Kani and Verus answer one way for one input: the body, its crate, the
    # seam, the manifest and the pinned tools.
    "cache": True,
    "inputs": None,
    "commits": [],
    # Measured 2026-12-02: 7.5 GB at the peak of the same run.
    "peak_gb": 8,
    # Kani and the compiler it starts run one harness at a time.
    "parallelism": PARALLELISM_SCRIPT,
}
