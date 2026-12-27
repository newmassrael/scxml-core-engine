# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The transmit side of the Link runtime: the seams of stdlib/link and what they
# import, with the index that names them, as tools/codegen/trees/link-runtime.toml
# declares them. runtime_c.bzl says what a declaration is, and runtime_rust.bzl what
# stands between the generator and a committed Rust file.

LINK_RUNTIME = json.decode(r"""
{
    "tree": "link-runtime",
    "committed": true,
    "generations": [
        {
            "documents": ["stdlib/link/*.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/link-runtime/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["stdlib/collection/slot_index.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/link-runtime/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["stdlib/seam/init_outcome.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/link-runtime/src/generated",
            "outputs": ["{stem}.rs"]
        }
    ],
    "indexes": [
        {
            "directory": "backends/rust/link-runtime/src/generated",
            "file": "mod.rs",
            "header": "// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial\n// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael\n\n//! The seams `sce:std/link/link_tx` and `link_lend` and what they import, generated.\n//!\n//! GENERATED -- DO NOT EDIT (tools/codegen/trees/link-runtime.toml).\n//! Each module is one document; they name one another as siblings\n//! (`super::tx_result`), which is why they share this parent.\n\n",
            "entries": [{"files": "*.rs", "line": "pub mod {module};\n"}]
        }
    ],
    "formats": [
        {"tool": "rustfmt", "directories": ["backends/rust/link-runtime/src/generated"]}
    ]
}
""")
