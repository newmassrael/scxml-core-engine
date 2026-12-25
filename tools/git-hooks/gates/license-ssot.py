# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `license-ssot`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# A compliance verdict — an AGPL-3.0 section 4 / MIT section 1 violation in a
# release tarball — that was reachable only after a push, on a check that
# needs nothing but bash and takes three hundredths of a second.
{
    "workflows": ["license-verify.yml"],
    "runner_workflow": True,
    # 2s where the landing queue judges it: the median of its last ten
    # landing runs in the integrator's timings.tsv (2026-11-28), the seat the
    # budget bounds ("The push budget" in gate_registry.py). It read
    # 0s warm on a developer's tree.
    "cost_s": 2,
    "summary": "license SSOT vs the tree it describes",
    # `package_embed.sh` writes `git describe` into the package's VERSION
    # file, which the licence check does not read.
    "cache": True,
    # The SSOT, the licence texts it names, its checker, and the record
    # (docs/adr/0176) with its reader and the module that answers each
    # tree's path. A fetched dependency's tree is in the store, outside the
    # repository, and is named by its archive's hash in the record. The one
    # committed tree, lua's, is listed at its root (the orphan check) and
    # its notice opened by name. Python lists `scripts/lib/` to import the
    # reader (the checker runs isolated, so nothing else is on its path). Written from the checker's reads; not yet confirmed by
    # `check learn`.
    "inputs": [
        "LICENSE*",
        "cmake/SCEThirdParty.cmake",
        "sce/sce_licenses.cmake",
        "scripts/lib/",
        "scripts/lib/sce_third_party.py",
        "scripts/verify_licenses.sh",
        "third_party/dependencies.json",
        "third_party/lua/**",
    ],
    "commits": [],
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    "not_at_submission":
        "it asks cmake where the tree of each dependency is, and cmake fetches "
        "a tree the store does not hold yet, so a push would wait for the "
        "network and fail where there is none",
    # What its unit does that could write, and why no other unit on the machine
    # sees it ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "scripts/verify_licenses.sh":
            "it reads the record and each dependency's tree, and cmake puts a tree "
            "the store lacks beside its place and renames it in, whole",
    },
}
