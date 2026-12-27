# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `formal-isolation`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Each commit of a push changes what a formal check says by itself and for a
# reason (docs/adr/0115, D11). Until this gate the push hook ran the Python judge
# inline, over the refs it published, and no lane ran it; the judge is now
# `sce-codegen formal isolation` (docs/adr/0146, order step 5), which the hook
# cannot run before the generator is built, so it is a gate unit handed the
# push's ranges, and the lane runs the same unit over its own.
{
    "workflows": ["formal-isolation.yml"],
    "runner_workflow": True,
    # The judge is `sce-codegen formal` (docs/adr/0146).
    "deps": ["codegen-build"],
    # In no image, since a landing judges it and starts none (docs/adr/0196, "a
    # landing starts no image"). What the image held for it is the libxml2 the
    # generator is linked with, given to the unit or built by it, which is the
    # machine's: bx.toml names the package among those every build machine has,
    # and the script says so where it is missing.
    "packages": ["libxml2-dev"],
    # A commit that changes what a check says changes a file of docs/formal, a
    # file docs/formal/proofs.json declares proved, or a seam document an
    # implementation of docs/formal/seams.json is held to, so those select it; a
    # commit that changes none changes no check. The self-test holds every proved
    # file and every seam document the manifests declare to these globs
    # (`formal-isolation-sees-every-proved-file`).
    # The judge's own source selects it too; a commit may change a judge beside a
    # check no more than any other file.
    "extra": ["docs/formal/**", "sce-build/crates/formal/**", "sce-build/crates/facade/formal/**",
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
              "backends/rust/formal-spec/**",
              "stdlib/link/link_tx.scxml",
              "stdlib/link/link_lend.scxml",
              "stdlib/clock/monotonic_clock.scxml",
              "backends/rust/seam-conformance/documents/stock.scxml",
              "backends/rust/seam-conformance/documents/sender.scxml",
              "backends/rust/seam-conformance/documents/label.scxml",
              "backends/rust/seam-conformance/documents/measure.scxml",
              "backends/rust/seam-conformance/documents/badge.scxml",
              "backends/rust/seam-conformance/documents/tx_slot.scxml"],
    # Not timed yet: git reads each commit of the push and its parent's
    # manifests, a second or two for the pushes this repository makes; the
    # generator it runs is `codegen-build`'s cost. Its first run reads it
    # (UNMEASURED_COST_CEILING in gate_registry.py).
    "cost_s": 3,
    "summary": "a commit that changes a formal check changes nothing else, for a reason",
    # The verdict is a function of the commits the ranges name, and their ids are
    # in the unit's argv (`--change-set`), so a kept pass is the same commits'.
    # Its unit asks bx for the tree's commit and its history (`commit` in the
    # plan), since a copy of the files alone has no range to read.
    # No inputs: the head it judges is one of those ids, and names every file of the
    # tree, so a key over fewer files would tell no two runs apart that this one does.
    "cache": True,
    "inputs": None,
    "commits": ["CHANGES"],
    "nothing_to_judge_without": {
        "SCE_GATE_CHANGE_RANGES":
            "which holds the commits it judges: a push's plan and its lane hand "
            "them over with --change-set <base>..<head>",
    },
    # Its own script's, which reads git. Its unit asks for the largest figure of
    # what it runs (`unit_peak_gb` in gate_registry.py), and it is given the
    # generator, so no build of the generator is among them.
    "peak_gb": 1,
    "parallelism": PARALLELISM_SCRIPT,
    # The judge is the one the landing built once: its own script does the same
    # with it, and `codegen-build` beside it builds none.
    "uses": {"sce-codegen": {}},
    # What its unit does that could write, and why no other unit on the machine
    # sees it ("The gates that run beside others on a machine" in
    # gate_registry.py).
    "beside_others": {
        "$codegen": "`formal isolation` asks git for the commits and prints what it "
                    "found, and writes no file",
        "pkg-config": "it reads where libxml2 is, and writes no file",
    },
}
