# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Go engine runtime's generated packages, as tools/codegen/trees/runtime-go.toml
# declares them: one package a document, so the place holds the document's name.
# runtime_c.bzl says what a declaration is.

RUNTIME_GO = json.decode(r"""
{
    "tree": "runtime-go",
    "committed": true,
    "generations": [
        {
            "documents": ["stdlib/engine/*.scxml"],
            "arguments": ["generate", "{src}", "--language", "go", "--output-dir", "{out}"],
            "place": "backends/go/runtime/generated/{stem}",
            "outputs": ["{stem}.go"]
        }
    ]
}
""")
