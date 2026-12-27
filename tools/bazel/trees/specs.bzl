# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The machines the specification workbench's crate is ruled by, as
# tools/codegen/trees/specs.toml declares them. runtime_c.bzl says what a declaration
# is. No checkout commits this tree: the build that compiles it generates it, and this
# one builds it as a target.

SPECS = json.decode(r"""
{
    "tree": "specs",
    "committed": false,
    "generations": [
        {
            "documents": ["sce-specs/machines/request_life/request_life.scxml"],
            "arguments": [
                "generate", "{src}", "--language", "rust", "--output-dir", "{out}"
            ],
            "place": "sce-specs/src/request_life/generated",
            "outputs": ["{stem}_sm.rs"]
        },
        {
            "documents": ["sce-specs/machines/import_life/import_life.scxml"],
            "arguments": [
                "generate", "{src}", "--language", "rust", "--output-dir", "{out}"
            ],
            "place": "sce-specs/src/import_life/generated",
            "outputs": ["{stem}_sm.rs"]
        }
    ],
    "formats": [
        {
            "tool": "rustfmt",
            "directories": [
                "sce-specs/src/*/generated"
            ]
        }
    ]
}
""")
