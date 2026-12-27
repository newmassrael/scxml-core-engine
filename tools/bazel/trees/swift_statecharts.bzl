# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Swift backend's statechart machines, as
# tools/codegen/trees/swift-statecharts.toml declares them.
#
# The declaration of a tree whose files its documents decide: the one action that
# writes it runs `sce-codegen materialize` over the tree's manifest and the files
# `given` names, glob patterns from the root of the module, and its output is the
# directory it wrote. A pattern below sce-build names one directory whole, which that
# package gives (sce-build/BUILD.bazel).
#
# No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

SWIFT_STATECHARTS = json.decode(r"""
{
    "tree": "swift-statecharts",
    "committed": false,
    "given": [
        "sce-build/tests/fixtures/swift_statecharts/**"
    ]
}
""")
