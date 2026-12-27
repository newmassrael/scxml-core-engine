# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Swift channel of the integration fixtures, as
# tools/codegen/trees/swift-integration.toml declares it.
# swift_statecharts.bzl says what a declaration of this form is.
#
# No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

SWIFT_INTEGRATION = json.decode(r"""
{
    "tree": "swift-integration",
    "committed": false,
    "given": [
        "integration_resources/**"
    ]
}
""")
