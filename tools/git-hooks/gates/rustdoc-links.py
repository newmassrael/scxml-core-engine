# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The registry entry of the gate `rustdoc-links`, read by that slug alone
# ("One file per gate" in tools/git-hooks/gate_table.py).
#
# Mirrors doc-check.yml. The numbered table mapped this to
# sce-rust-runtime-no-std.yml while the gate's own comment named
# doc-check.yml; the two share the `backends/rust/runtime/**` trigger,
# so the mismatch never showed as a missed run except for edits to
# doc-check.yml itself.
{
    "workflows": ["doc-check.yml"],
    "runner_workflow": True,
    # It documented sce-rust-runtime alone in 4s. Over every library and
    # feature profile it read 755s on a build machine (2026-12-04,
    # the landing queue's own selection of this change), each profile
    # checking the dependencies under its own features. That is past the
    # push budget alone, so by the rule that derives the set it leaves the
    # push and doc-check.yml judges it after landing. sce-build joined on
    # 2026-12-04, documented with its private items in three profiles: 129s
    # with all its features, 23s and 24s with its defaults and with none
    # (on another build machine), so the sum is 755s + 176s.
    "ci_only": "931s over every library and feature profile. doc-check.yml "
               "runs it on any Rust source or manifest.",
    "cost_s": 931,
    "summary": "cargo doc, rustdoc warnings denied, every library and feature profile",
    "cache": True,
    "inputs": None,
    "whole_tree": "reads-at-run-time",
    "commits": [],
    "peak_gb": 5,
    "parallelism": PARALLELISM_COMPILE,
}
