# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Swift backend's machines of the ECMAScript data model, as
# tools/codegen/trees/swift-ecmascript.toml declares them.
# swift_statecharts.bzl says what a declaration of this form is.
#
# No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

SWIFT_ECMASCRIPT = json.decode(r"""
{
    "tree": "swift-ecmascript",
    "committed": false,
    "given": [
        "resources/279/**",
        "resources/321/**",
        "resources/444/**",
        "resources/550/**",
        "sce-build/tests/fixtures/formal_properties/**",
        "sce-build/tests/fixtures/swift_ecmascript/**"
    ]
}
""")
