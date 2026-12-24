# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `formal-seams`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The bodies of the seams under Kani and CBMC, as docs/formal/seams.json declares
# them (docs/adr/0170, D4 to D6, and the amendment of order step 4), and the
# Rust body of a pure seam under Verus beside Kani (docs/adr/0170, the
# amendment in order step 7).
#
# `ci_only`: the push set runs on a developer's machine, which need not carry
# Kani, Verus, the releases they run on and CBMC (bx.toml declares them for the
# build machines), and one run is the better part of half an hour.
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
    # of the harnesses, of the specification, of the contracts all are written
    # from and of the seam's interface; the seam documents and the
    # enumerations they import; the crates of the Rust bodies with what they
    # depend on; and the C11 bodies with the headers they compile against. The
    # self-test holds every seam, body, crate, header and directory the manifest
    # declares to these globs (`formal-seams-sees-every-implementation`), and
    # `the_seams_lane_is_started_by_every_file_a_judgement_reads` holds the
    # workflow's paths, which are these, to every file the judge itself lists
    # (`formal seams --list-units`, docs/adr/0238, D3).
    "extra": ["docs/formal/seams.json", "sce-build/src/formal/**",
              "sce-build/src/forge/generator/seam_contract.rs",
              "sce-build/src/forge/generator/seam_harness.rs",
              "sce-build/src/forge/generator/seam_harness_c11.rs",
              "sce-build/src/forge/generator/seam_interface.rs",
              "sce-build/src/forge/generator/seam_verus.rs",
              # The reading of a world call the harness shares with the
              # simulated world (docs/adr/0178, D6).
              "sce-build/src/forge/generator/seam_world.rs",
              "tools/codegen/templates/forge/rust/seam.rs.jinja2",
              "tools/codegen/templates/forge/rust/seam_harness.rs.jinja2",
              "tools/codegen/templates/forge/rust/seam_verus.rs.jinja2",
              "tools/codegen/templates/forge/c/seam.h.jinja2",
              "tools/codegen/templates/forge/c/seam_harness.c.jinja2",
              "stdlib/clock/**", "stdlib/link/**", "stdlib/seam/**",
              # The index a record of stdlib/link holds a handle in, which the
              # crate's tree generates beside the records that use it.
              "stdlib/collection/slot_index.scxml",
              "backends/rust/link-runtime/**", "backends/rust/portable-bytes/**",
              "backends/rust/contract-observer/**",
              # The runtime the generated units of a seam name its portable
              # types through, and what it depends on.
              "backends/rust/forge-runtime/**", "backends/rust/json-text/**",
              "backends/rust/seam-conformance/**",
              # What the runtime takes in turn, by a dependency or by a path
              # in a source, and the text tables its packages' tests hold.
              "backends/rust/decimal/**", "backends/rust/regexp/**",
              "backends/rust/formal-spec/**",
              "tests/forge/expected/views/**", "tests/json_text/**",
              "unicode/NormalizationTest.txt",
              # The workspace the crates are members of, its lock, and cargo's
              # configuration.
              "Cargo.toml", "Cargo.lock", ".cargo/config.toml",
              "backends/c/runtime/seams/**", "backends/c/runtime/include/**",
              "backends/c/forge-runtime/include/**"],
    "ci_only": "Each body is proved by Kani, and each of its mutants refused, one "
               "process at a time: 1400s for the three bodies of link_tx and their "
               "four mutants, measured 2026-12-02 on a build machine with Kani, which "
               "the push set's machine need not carry, nor the Verus a pure seam's "
               "body is specified with, nor the CBMC a C11 body is proved by. "
               "formal-seams.yml runs it on "
               "every change to a body, a seam or its judge.",
    # Not timed as a gate yet: the judge alone took 1400s on a build machine
    # (2026-12-02), one core busy, beside the generator's build of
    # `codegen-build`. Its first run reads it (UNMEASURED_COST_CEILING in
    # gate_registry.py).
    "cost_s": 1400,
    "summary": "bodies of the seams under Kani, Verus and CBMC, each break refused",
    # Kani, Verus and CBMC answer one way for one input: the body, its crate or
    # its headers, the seam, the manifest and the pinned tools.
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    # Measured 2026-12-02: 7.5 GB at the peak of the same run.
    "peak_gb": 8,
    # Kani and the compiler it starts run one harness at a time.
    "parallelism": PARALLELISM_SCRIPT,
}
