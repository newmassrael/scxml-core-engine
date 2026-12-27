# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Swift Mesh library's generated part, as tools/codegen/trees/mesh-swift.toml
# declares it: the standard Mesh documents.
# runtime_c.bzl says what a declaration is. No checkout commits this tree: the
# build that compiles it generates it, and this one builds it as a target.

MESH_SWIFT = json.decode(r"""
{
    "tree": "mesh-swift",
    "committed": false,
    "generations": [
        {
            "documents": ["stdlib/mesh/*.scxml"],
            "arguments": [
                "generate", "{src}", "--language", "swift", "--output-dir", "{out}"
            ],
            "place": "backends/swift/mesh/Sources/SceMesh/Generated",
            "outputs": ["{pascal}.swift"]
        }
    ]
}
""")
