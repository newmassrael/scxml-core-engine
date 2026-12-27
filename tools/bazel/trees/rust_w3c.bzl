# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The W3C conformance suite in Rust, as tools/codegen/trees/rust-w3c.toml declares it.
# swift_statecharts.bzl says what a declaration of this form is.
#
# No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

RUST_W3C = json.decode(r"""
{
    "tree": "rust-w3c",
    "committed": false,
    "given": [
        "resources/**",
        "tests/w3c/conformance/fixtures.json"
    ]
}
""")
