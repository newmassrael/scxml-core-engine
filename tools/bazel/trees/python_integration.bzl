# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Python channel of the integration fixtures, as
# tools/codegen/trees/python-integration.toml declares it.
# swift_statecharts.bzl says what a declaration of this form is.
#
# No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

PYTHON_INTEGRATION = json.decode(r"""
{
    "tree": "python-integration",
    "committed": false,
    "given": [
        "examples/ai_loop/ai_loop.scxml",
        "integration_resources/**",
        "sce-build/tests/fixtures/event_schema/**",
        "sce-build/tests/fixtures/formal_properties/**",
        "sce-build/tests/fixtures/host_processor/**",
        "sce-build/tests/fixtures/route_rests_on_a_question/**",
        "tests/integration/*.scxml"
    ]
}
""")
