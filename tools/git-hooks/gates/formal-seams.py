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
    # One part of the bodies when SCE_FORMAL_SEAMS_SHARD names `k/N`
    # (`shard_units` in sce-build/crates/formal/src/formal/seams.rs): a body and its
    # mutants are one unit, weighed by the seconds docs/formal/seams.json gives it.
    # A plan makes one unit per part (`shard_count`), read from the lane's jobs.
    "shard_env": "SCE_FORMAL_SEAMS_SHARD",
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
    "extra": ["docs/formal/seams.json", "sce-build/crates/formal/**", "sce-build/crates/facade/formal/**",
              "tools/formal/**",
              "sce-build/crates/emit/src/forge/generator/seam_contract.rs",
              "sce-build/crates/emit/src/forge/generator/seam_harness.rs",
              "sce-build/crates/emit/src/forge/generator/seam_harness_c11.rs",
              "sce-build/crates/emit/src/forge/generator/seam_interface.rs",
              "sce-build/crates/emit/src/forge/generator/seam_verus.rs",
              # The reading of a world call the harness shares with the
              # simulated world (docs/adr/0178, D6).
              "sce-build/crates/emit/src/forge/generator/seam_world.rs",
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
              "backends/rust/text/**", "backends/rust/formal-spec/**",
              "tests/forge/expected/views/**", "tests/json_text/**",
              "unicode/NormalizationTest.txt",
              # The workspace the crates are members of, its lock, and cargo's
              # configuration.
              "Cargo.toml", "Cargo.lock", ".cargo/config.toml",
              "backends/c/runtime/seams/**", "backends/c/runtime/include/**",
              "backends/c/forge-runtime/include/**",
              # The suite of the test named in `ignored_tests` below, and what
              # runs it by name.
              "sce-build/tests/formal_judge.rs",
              "scripts/lib/ignored_tests.sh",
              # What the repository of the tools that test is given is made from:
              # the module and its settings, its rule and the installers it runs
              # (the one of Rust is below), and the pinned Bazel.
              "MODULE.bazel", ".bazelversion", ".bazelrc", ".bazelignore",
              "BUILD.bazel", "sce-build/BUILD.bazel", "tools/bazel/**",
              "scripts/lib/bazel_pins.sh",
              # The deployment whose build holds a verdict (docs/adr/0238, order
              # step 4), which the rules above judge.
              "tests/seam_deployment/**"],
    # The test marked `#[ignore]` that this gate runs by name with `--ignored`: it
    # needs Kani, Verus, CBMC and the Rust releases they run on, which no Rust lane
    # has and this gate installs. The registry's self-test
    # (`ignored-tests-are-run`) holds it to being ignored in its file, the file to
    # this gate's triggers, and the gate's script to naming it.
    "ignored_tests": {
        "sce-build/tests/formal_judge.rs": [
            # A judgement whose tools and packages are declared inputs is given
            # nothing else of the machine (docs/adr/0238, order step 3).
            "the_pinned_tools_reach_a_verdict_with_nothing_the_run_does_not_declare",
        ],
    },
    "ci_only": "Each body is proved by Kani, and each of its mutants refused, one "
               "process at a time: 1400s for the three bodies of link_tx and their "
               "four mutants, measured 2026-12-02 on a build machine with Kani, which "
               "the push set's machine need not carry, nor the Verus a pure seam's "
               "body is specified with, nor the CBMC a C11 body is proved by. "
               "formal-seams.yml runs it in four parts on "
               "every change to a body, a seam or its judge.",
    # Not timed as a gate yet: the judge alone took 1400s on a build machine
    # (2026-12-02), one core busy, beside the generator's build of
    # `codegen-build`. The test it runs by name adds the build of sce-build's
    # `formal_judge` suite and the proof of two small bodies, and the fixture
    # deployment a build of the generator by Bazel and four proofs. Its first run reads
    # it (UNMEASURED_COST_CEILING in gate_registry.py).
    "cost_s": 1400,
    "summary": "bodies of the seams under Kani, Verus and CBMC, each break refused",
    # Kani, Verus and CBMC answer one way for one input: the body, its crate or
    # its headers, the seam, the manifest and the pinned tools.
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    # The judge's peak was 7.5 GB (2026-12-02). The build of the `formal_judge`
    # suite is the larger part since: a unit that builds it beside the generator
    # was measured at up to 14.1 GiB committed (formal-parse.py, 2026-12-10 to
    # 2026-12-13).
    "peak_gb": 16,
    # Kani and the compiler it starts run one harness at a time; the build of the
    # suite runs as wide as the unit is granted.
    "parallelism": PARALLELISM_COMPILE,
}
