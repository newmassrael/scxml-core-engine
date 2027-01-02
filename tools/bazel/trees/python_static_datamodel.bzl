# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Python machines of the static data model, as
# tools/codegen/trees/python-static-datamodel.toml declares them.
# swift_statecharts.bzl says what a declaration of this form is.
#
# No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

PYTHON_STATIC_DATAMODEL = json.decode(r"""
{
    "tree": "python-static-datamodel",
    "committed": false,
    "given": [
        "sce-build/kind-examples/**",
        "sce-build/tests/fixtures/formal_properties/**",
        "sce-build/tests/fixtures/static_datamodel/**",
        "sce-build/tests/fixtures/test_profile/**",
        "sce-build/tests/fixtures/ttcn3_export/**",
        "sce-build/tests/fixtures/union/**",
        "tests/integration/*.scxml"
    ]
}
""")
