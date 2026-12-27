# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `embed-manifest-failfast`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Guards the clang degraded-AST regression in the manifest emitter.
# Its own lane in the embed workflow rather than a step in the smoke
# job: it needs clang and a second, and the smoke build takes seven
# minutes. Until that lane existed the emitter was outside every CI
# trigger — `embed-vendor-smoke.yml` filtered on package/verify but
# not on `emit_embed_manifest.sh` — so this ran at push time and
# nowhere else, which `--no-verify` skips.
{
    "workflows": ["embed-vendor-smoke.yml"],
    "runner_workflow": True,
    # 4s where the landing queue judges it: the median of its last ten
    # landing runs in the integrator's timings.tsv (2026-11-28), the seat the
    # budget bounds ("The push budget" in gate_registry.py). It read
    # 0s warm on a developer's tree.
    "cost_s": 4,
    # Hosted: a landing would pull or build an image for four seconds of work
    # (docs/adr/0196, "a landing starts no image").
    "ci_only": "it runs in the host image, and a landing starts none "
               "(docs/adr/0196, the amendment of 2026-12-28). A landing whose "
               "change moves the manifest has the queue emit it by "
               "regen-embed-manifest, and embed-vendor-smoke.yml runs this "
               "case on every push of main that touches the emitter.",
    "summary": "emit_embed_manifest fail-fast case",
    # It runs in the host image wherever it runs (ADR 0145): the runner runs
    # `scripts/gate` inside the image its Containerfile addresses, so the
    # hosted lane, a build machine and a workstation judge it in one
    # environment, and no lane installs a package for it. A machine takes its
    # unit only where docker runs (`needs`).
    "container": "tools/ci-images/host/Containerfile",
    "needs": ["docker"],
    # What its lane sets for it, handed into the image (`container_env`):
    # a missing clang-19 as a failure rather than a skip.
    "container_env": ["SCE_REQUIRE_TOOLS"],
    # Kept only from a landing unit, where the skip below cannot pass; the
    # image the gate runs in holds clang-19.
    "cache": True,
    "kept_only_from_a_landing": "`scripts/test_emit_manifest_fail_fast.sh` "
                            "skips and exits 0 on a machine without "
                            "clang++-19",
    # Read by `check learn` (2026-11-24, bx 340e9f9e): the fail-fast case,
    # the emitter it drives and the two Python modules the emitter runs.
    # The run lists `scripts/`. The case writes its header tree under a
    # temporary directory, so nothing of `sce/include` is read. The image's
    # build context is in the unit's key through `unit_inputs`. Since the
    # emitter takes its include roots from the record (docs/adr/0176) it
    # also reads the record, its reader (importing which lists
    # `scripts/lib/`) and the module that answers each tree's path, and
    # since it takes the cores of its run, the script that says how many;
    # those five are written from the emitter's reads, not yet confirmed by
    # `check learn`.
    "inputs": [
        "cmake/SCEThirdParty.cmake",
        "scripts/",
        "scripts/_embed_manifest_filter.py",
        "scripts/embed_manifest.py",
        "scripts/emit_embed_manifest.sh",
        "scripts/lib/",
        "scripts/lib/sce_build_jobs.sh",
        "scripts/lib/sce_third_party.py",
        "scripts/test_emit_manifest_fail_fast.sh",
        "third_party/dependencies.json",
    ],
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    # What its unit does that could write, and why no other unit on the machine
    # sees it ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "scripts/test_emit_manifest_fail_fast.sh":
            "it plants its header in a package it makes with mktemp, and has the "
            "manifest emitted there",
    },
}
