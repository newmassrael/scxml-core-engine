# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Swift machines of the static data model and the algorithms of the shared
# conformance fixtures, as tools/codegen/trees/swift-static-datamodel.toml declares
# them.
# swift_statecharts.bzl says what a declaration of this form is.
#
# No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

SWIFT_STATIC_DATAMODEL = json.decode(r"""
{
    "tree": "swift-static-datamodel",
    "committed": false,
    "given": [
        "sce-build/kind-examples/**",
        "sce-build/tests/fixtures/formal_properties/**",
        "sce-build/tests/fixtures/host_processor/**",
        "sce-build/tests/fixtures/instance/**",
        "sce-build/tests/fixtures/static_datamodel/**",
        "sce-build/tests/fixtures/test_profile/**",
        "sce-build/tests/fixtures/ttcn3_export/**",
        "sce-build/tests/fixtures/union/**",
        "stdlib/**",
        "tests/forge/conformance/bounded_collection/**",
        "tests/forge/conformance/broadcast_log_context/**",
        "tests/forge/conformance/codec_cbor_open_enum/**",
        "tests/forge/conformance/fixtures.json",
        "tests/forge/conformance/numerical_reference.json",
        "tests/forge/resources/**",
        "tests/integration/*.scxml"
    ]
}
""")
