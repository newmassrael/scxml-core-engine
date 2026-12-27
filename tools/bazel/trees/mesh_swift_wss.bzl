# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The peer table of the loopback client the Swift WebSocket tests dial with, as
# tools/codegen/trees/mesh-swift-wss.toml declares it.
# runtime_c.bzl says what a declaration is. No checkout commits this tree: the
# build that compiles it generates it, and this one builds it as a target.

MESH_SWIFT_WSS = json.decode(r"""
{
    "tree": "mesh-swift-wss",
    "committed": false,
    "generations": [
        {
            "documents": ["tests/mesh/wss_loopback/client.scxml"],
            "arguments": [
                "generate", "{src}",
                "--deploy", "tests/mesh/wss_loopback/deploy.yaml",
                "--language", "swift", "--transport-only",
                "--input-root", "tests/mesh/wss_loopback",
                "--output-dir", "{out}"
            ],
            "place": "backends/swift/mesh-wss/Tests/SceMeshWssTests/Generated",
            "outputs": ["{pascal}MeshPeers.swift"],
            "inputs": [
                "tests/mesh/wss_loopback/deploy.yaml",
                "tests/mesh/wss_loopback/server.scxml"
            ]
        }
    ]
}
""")
