# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Rust machines of the static data model, as
# tools/codegen/trees/rust-static-datamodel.toml declares them.
# swift_statecharts.bzl says what a declaration of this form is.
#
# No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

RUST_STATIC_DATAMODEL = json.decode(r"""
{
    "tree": "rust-static-datamodel",
    "committed": false,
    "given": [
        "sce-build/kind-examples/**",
        "sce-build/tests/fixtures/blob_machine/**",
        "sce-build/tests/fixtures/decimal_machine/**",
        "sce-build/tests/fixtures/formal_properties/**",
        "sce-build/tests/fixtures/graph_machine/**",
        "sce-build/tests/fixtures/in_place/**",
        "sce-build/tests/fixtures/lent_payload/**",
        "sce-build/tests/fixtures/message_text/**",
        "sce-build/tests/fixtures/normal_forms/**",
        "sce-build/tests/fixtures/readable_by_members/**",
        "sce-build/tests/fixtures/readable_by_person/**",
        "sce-build/tests/fixtures/readable_view/**",
        "sce-build/tests/fixtures/static_datamodel/**",
        "sce-build/tests/fixtures/test_profile/**",
        "sce-build/tests/fixtures/ttcn3_export/**",
        "sce-build/tests/fixtures/union/**",
        "sce-build/tests/fixtures/view_machine/**"
    ]
}
""")
