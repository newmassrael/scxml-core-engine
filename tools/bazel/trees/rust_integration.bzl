# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Rust channel of the integration fixtures, as
# tools/codegen/trees/rust-integration.toml declares it.
# swift_statecharts.bzl says what a declaration of this form is.
#
# No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

RUST_INTEGRATION = json.decode(r"""
{
    "tree": "rust-integration",
    "committed": false,
    "given": [
        "backends/rust/seam-conformance/documents/**",
        "examples/ai_loop/ai_loop.scxml",
        "integration_resources/**",
        "sce-build/tests/fixtures/event_schema/**",
        "sce-build/tests/fixtures/followed_decimals/**",
        "sce-build/tests/fixtures/formal_properties/**",
        "sce-build/tests/fixtures/host_processor/**",
        "sce-build/tests/fixtures/readable_by_person/**",
        "sce-build/tests/fixtures/static_datamodel/**",
        "sce-build/tests/fixtures/tables_by_rows/**",
        "sce-build/tests/fixtures/view_machine/**",
        "stdlib/journal/**",
        "stdlib/scim/**",
        "tests/integration/*.scxml",
        "tests/integration/observing/**",
        "tests/integration/revoking/**",
        "tests/integration/static_class/**"
    ]
}
""")
