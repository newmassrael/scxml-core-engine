# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Swift engine runtime's generated types, as
# tools/codegen/trees/runtime-swift.toml declares them: a file is named for the
# type it holds. runtime_c.bzl says what a declaration is.

RUNTIME_SWIFT = json.decode(r"""
{
    "tree": "runtime-swift",
    "committed": true,
    "generations": [
        {
            "documents": ["stdlib/engine/*.scxml"],
            "arguments": ["generate", "{src}", "--language", "swift", "--output-dir", "{out}"],
            "place": "backends/swift/runtime/Sources/SceRuntime/Generated",
            "outputs": ["{pascal}.swift"]
        }
    ]
}
""")
