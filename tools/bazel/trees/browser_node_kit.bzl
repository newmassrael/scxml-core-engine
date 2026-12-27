# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The machine of the browser node's kit, as tools/codegen/trees/browser-node-kit.toml
# declares it.
# swift_statecharts.bzl says what a declaration of this form is.
#
# No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

BROWSER_NODE_KIT = json.decode(r"""
{
    "tree": "browser-node-kit",
    "committed": false,
    "given": [
        "backends/rust/browser-node/kit/machine/documents/**"
    ]
}
""")
