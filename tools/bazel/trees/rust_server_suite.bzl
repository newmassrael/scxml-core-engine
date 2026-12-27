# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# What the server suite generates, as tools/codegen/trees/rust-server-suite.toml
# declares it.
# swift_statecharts.bzl says what a declaration of this form is.
#
# No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

RUST_SERVER_SUITE = json.decode(r"""
{
    "tree": "rust-server-suite",
    "committed": false,
    "given": [
        "tests/server/deployments/**",
        "tests/server/documents/**"
    ]
}
""")
