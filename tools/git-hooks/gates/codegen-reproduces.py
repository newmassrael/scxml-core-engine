# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `codegen-reproduces`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Whether two builds of the generator from one commit are one file. The action
# `sce-codegen` of bx.toml makes it in one copy (`reproducible = false`) and
# hands it to every run of a landing that reads it, so what a second copy would
# have said is asked here, off the landing's path
# (scripts/gates/codegen-reproduces.sh says what the two builds differ in;
# docs/adr/0097, the amendment "the generator is built once for a landing").
# The self-test ties the two together
# (`the-generators-bytes-are-compared-once`).
{
    "workflows": ["codegen-reproduces.yml"],
    "runner_workflow": True,
    # Runs in the host image (tools/ci-images/host, docs/adr/0145), which carries
    # the libxml2 the generator is linked against.
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # How the product is built, and what decides it for every crate at once. No
    # `builds`, which would name every source of the generator: a source moves on
    # four landings of ten, and the nightly run judges those.
    "extra": ["scripts/build_codegen_product.sh",
              "scripts/lib/reproducible_paths.sh", "scripts/lib/sce_codegen.sh",
              "Cargo.lock", "rust-toolchain.toml", ".cargo/**",
              "sce-build/build.rs"],
    "ci_only": "it compiles the generator twice from nothing, which is the time "
               "a landing is spared by building it once, and what a red here "
               "costs until it is repaid is time as well: a run that is given "
               "other bytes is judged on those bytes. codegen-reproduces.yml "
               "runs it every night and on a change to how the generator is "
               "built.",
    # Not timed yet: two cold builds of the generator at the 2m49s to 3m59s each
    # took on the build machines (landing item 920), with the longer taken twice.
    # Its first run reads it (UNMEASURED_COST_CEILING in gate_registry.py).
    "cost_s": 480,
    "summary": "two builds of sce-codegen from one commit are one file",
    "cache": False,
    "no_cache_reason": "what it looks for need not show in every build (an order "
                       "that changes from run to run can come out the same "
                       "twice), so each run of it is another sample and a kept "
                       "pass would end the sampling",
    "inputs": None,
    "commits": ["HEAD"],
    # One cold build at a time, each the build `codegen-build` makes.
    "peak_gb": PEAK_GENERATOR_BUILD,
    "parallelism": PARALLELISM_COMPILE,
}
