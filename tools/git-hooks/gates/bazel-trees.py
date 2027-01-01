# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `bazel-trees`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# The criterion of docs/adr/0237, step (b): `bazel test` of the holding of
# every committed tree the module declares, `//:every_tree_is_the_committed_tree`,
# which builds the generator from the BUILD.bazel files beside its crates'
# manifests, runs one action per generation and compares each file it writes
# with the committed one, and the build of every other tree, one whose documents
# decide its files in one action (scripts/gates/bazel-trees.sh). The BUILD files
# are held to the manifests by
# sce-repository-tests/tests/the_bazel_crates_are_the_crates_cargo_builds.rs, and the
# trees' declarations to their manifests by
# sce-build/tests/the_bazel_trial_declares_what_the_generator_writes.rs; this
# is the run of what those two hold without Bazel.
#
# It then builds and runs a consumer that takes this checkout as its module
# (scripts/smoke_bazel_consumer.sh rust; docs/adr/0238, D5 and order step 5), whose
# first work is the generator again, and has Bazel refuse the targets that consumer may
# not have (D2, order step 6).
#
# `cost_s` is an ESTIMATE, absent from COST_MEASURED: the gate has no timed run
# on a build host. A cold run fetches the Rust release and every crate of
# Cargo.lock the generator links, and compiles them and the generator, as a cold
# cargo build of the generator does, before it runs the generations. Those of the
# trees whose files are declared are seconds; what the thousands of the trees
# materialized whole take is not measured either. The hosted jobs of 2026-12-27 took
# 678 and 898 seconds with the 17 trees declared then, before those; the consumer's
# build is priced as another such run. Time `scripts/gate bazel-trees` on a build host
# and date it here.
{
    "workflows": ["bazel-trees.yml"],
    "runner_workflow": True,
    # It runs in the host image wherever it runs (ADR 0145): the image holds
    # the pinned Bazel at BAZEL_ROOT, and the C compiler, pkg-config, libxml2
    # and libclang the build scripts of libxml and tree-sitter run with (the
    # amendment of 2026-12-17, item 6). A machine takes its unit only where
    # docker runs (`needs`).
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    "ci_only": "minutes long, estimated rather than measured: a Bazel build "
               "of the generator and its crates from a cold output base, "
               "which shares nothing with the cargo builds of the push's "
               "other gates. bazel-trees.yml runs it after landing.",
    "cost_s": 2400,
    "summary": "every tree Bazel generates is its committed tree, and a consumer builds with the module",
    # What the run reads, which the workflow's `paths:` lists, as
    # `ci-only-coverage` holds: the module and its settings, every BUILD file
    # and rule, the pins, crate_universe's manifests and lock, the crates the
    # generator is built from, the members of its witness and the run-time
    # files its build script compiles in, and the trees' documents and
    # committed files.
    "extra": ["MODULE.bazel", ".bazelversion", ".bazelrc", ".bazelignore",
              "BUILD.bazel", "**/BUILD.bazel", "**/*.bzl", "tools/bazel/**",
              "scripts/lib/bazel_pins.sh",
              # The module this one takes for its own builds alone, which every
              # build of this one resolves.
              "tests/seam_deployment/MODULE.bazel",
              # The consumer that takes this checkout as its module: the smoke
              # that writes it, its package, and the documents and the body
              # it is given from the crate that runs the same machine.
              "scripts/smoke_bazel_consumer.sh",
              "tests/bazel_consumer/rust/**",
              "tests/seam_consumer/documents/dispenser.scxml",
              "tests/seam_consumer/documents/kiosk.scxml",
              "tests/seam_consumer/src/cup_dispenser.rs",
              "Cargo.toml", "Cargo.lock", "cargo-bazel-lock.json",
              "sce-build-wasm/Cargo.toml",
              "sce-forge-goldens/Cargo.toml", "sce-repository-tests/Cargo.toml",
              "sce-revision/Cargo.toml", "sce-specs/Cargo.toml",
              "sce-ttcn3-validator/Cargo.toml",
              "backends/rust/**/Cargo.toml", "tests/server/Cargo.toml",
              "examples/test_manager/Cargo.toml",
              "tests/test_manager/Cargo.toml",
              "sce-build/**", "sce-codegen-build/**",
              "backends/rust/runtime/**", "backends/rust/portable-bytes/**",
              "backends/rust/decimal/**", "backends/rust/regexp/**",
              "backends/rust/json-text/**",
              "backends/rust/contract-observer/**",
              "backends/rust/view-reference/**",
              "backends/rust/text/**",
              "backends/rust/tensor-graph-reference/**",
              "backends/rust/forge-runtime/**", "backends/rust/crypto/**",
              "backends/rust/session-store/**",
              "backends/rust/runtime-digest/**",
              "stdlib/**", "tools/codegen/**", "schemas/**",
              "docs/formal/**", "tools/formal/**",
              "backends/go/tests/go.sum", "backends/go/tests/harness/**",
              "backends/kotlin/runtime/src/commonMain/kotlin/com/sce/runtime/StateMachineEngine.kt",
              "backends/kotlin/test-harness/src/main/**",
              "backends/python/runtime/sce_runtime/policy.py",
              "backends/python/tests/conftest.py",
              "backends/rust/tests/src/harness.rs",
              "sce/include/scripting/**",
              "sce/include/static/StaticExecutionEngine.h",
              "sce/src/parsing/scxml_content_model.json",
              "unicode/pin.toml",
              "backends/kotlin/method-size/fixtures/**",
              "backends/kotlin/tests/fixtures/jvm_long_text/**",
              "backends/rust/browser-node/kit/machine/documents/**",
              "backends/rust/seam-conformance/documents/**",
              "examples/ai_loop/**", "integration_resources/**",
              "resources/**", "sce-specs/machines/**",
              "tests/forge/conformance/fixtures.json",
              "tests/forge/conformance/numerical_reference.json",
              "tests/forge/conformance/bounded_collection/**",
              "tests/forge/conformance/broadcast_log_context/**",
              "tests/forge/conformance/codec_cbor_open_enum/**",
              "tests/forge/resources/**", "tests/integration/*.scxml",
              "tests/integration/observing/**",
              "tests/integration/revoking/**",
              "tests/integration/static_class/**",
              "tests/mesh/wss_loopback/**",
              "tests/server/deployments/**", "tests/server/documents/**",
              "tests/w3c/conformance/fixtures.json",
              "backends/rust/link-runtime/src/generated/**",
              "backends/rust/seam-conformance/c11/generated/**",
              "backends/rust/seam-conformance/src/generated/**",
              "backends/c/runtime/include/sce/generated/**",
              "backends/c/runtime/seams/generated/**",
              "backends/go/runtime/generated/**",
              "backends/kotlin/runtime/src/commonMain/kotlin/generated/**",
              "backends/python/runtime/sce_runtime/generated/**",
              "backends/swift/runtime/Sources/SceRuntime/Generated/**",
              "sce/include/generated/**"],
    "cache": True,
    "inputs": None,
    "whole_tree": "in-an-image",
    "commits": [],
    "peak_gb": 8,
    "parallelism": PARALLELISM_COMPILE,
}
