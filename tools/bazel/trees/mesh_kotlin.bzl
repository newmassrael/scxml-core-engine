# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Kotlin Mesh library's generated part, as tools/codegen/trees/mesh-kotlin.toml
# declares it: the standard Mesh documents, and the peer table of the loopback
# client its tests dial with.
# runtime_c.bzl says what a declaration is. No checkout commits this tree: the
# build that compiles it generates it, and this one builds it as a target.

MESH_KOTLIN = json.decode(r"""
{
    "tree": "mesh-kotlin",
    "committed": false,
    "generations": [
        {
            "documents": ["stdlib/mesh/*.scxml"],
            "arguments": [
                "generate", "{src}", "--language", "kotlin", "--output-dir", "{out}"
            ],
            "place": "backends/kotlin/mesh/src/commonMain/kotlin/generated",
            "outputs": ["{pascal}.kt"]
        },
        {
            "documents": ["tests/mesh/wss_loopback/client.scxml"],
            "arguments": [
                "generate", "{src}",
                "--deploy", "tests/mesh/wss_loopback/deploy.yaml",
                "--language", "kotlin", "--transport-only",
                "--input-root", "tests/mesh/wss_loopback",
                "--output-dir", "{out}"
            ],
            "place": "backends/kotlin/mesh/src/jvmTest/kotlin/com/sce/generated/client",
            "outputs": ["{pascal}MeshPeers.kt"],
            "inputs": [
                "tests/mesh/wss_loopback/deploy.yaml",
                "tests/mesh/wss_loopback/server.scxml"
            ]
        }
    ]
}
""")
