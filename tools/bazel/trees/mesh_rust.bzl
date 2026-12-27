# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Rust Mesh library's generated part, as tools/codegen/trees/mesh-rust.toml
# declares it: the standard Mesh documents, the standard rate limiter, and the peer
# table of the loopback server the crate's example answers as.
# runtime_c.bzl says what a declaration is. No checkout commits this tree: the
# build that compiles it generates it, and this one builds it as a target.

MESH_RUST = json.decode(r"""
{
    "tree": "mesh-rust",
    "committed": false,
    "generations": [
        {
            "documents": ["stdlib/mesh/*.scxml"],
            "arguments": [
                "generate", "{src}", "--language", "rust", "--output-dir", "{out}"
            ],
            "place": "backends/rust/mesh/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["stdlib/rate/*.scxml"],
            "arguments": [
                "generate", "{src}", "--language", "rust", "--output-dir", "{out}"
            ],
            "place": "backends/rust/mesh/src/generated_rate",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["tests/mesh/wss_loopback/server.scxml"],
            "arguments": [
                "generate", "{src}",
                "--deploy", "tests/mesh/wss_loopback/deploy.yaml",
                "--language", "rust", "--transport-only",
                "--input-root", "tests/mesh/wss_loopback",
                "--output-dir", "{out}"
            ],
            "place": "backends/rust/mesh/examples/generated",
            "outputs": ["{stem}_mesh_peers.rs"],
            "inputs": [
                "tests/mesh/wss_loopback/deploy.yaml",
                "tests/mesh/wss_loopback/client.scxml"
            ]
        }
    ],
    "formats": [
        {
            "tool": "rustfmt",
            "directories": [
                "backends/rust/mesh/src/generated",
                "backends/rust/mesh/src/generated_rate",
                "backends/rust/mesh/examples/generated"
            ]
        }
    ]
}
""")
