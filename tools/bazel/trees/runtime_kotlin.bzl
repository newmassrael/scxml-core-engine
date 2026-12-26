# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Kotlin engine runtime's generated types, as
# tools/codegen/trees/runtime-kotlin.toml declares them: a file is named for the
# type it holds. runtime_c.bzl says what a declaration is.

RUNTIME_KOTLIN = json.decode(r"""
{
    "tree": "runtime-kotlin",
    "committed": true,
    "generations": [
        {
            "documents": ["stdlib/engine/*.scxml"],
            "arguments": ["generate", "{src}", "--language", "kotlin", "--output-dir", "{out}"],
            "place": "backends/kotlin/runtime/src/commonMain/kotlin/generated",
            "outputs": ["{pascal}.kt"]
        }
    ]
}
""")
