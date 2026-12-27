# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The seams whose bodies the repository proves, generated for Rust, and the one that
# has a C11 body for C11 as well, as tools/codegen/trees/seam-conformance.toml
# declares them. `tx_slot` imports the enumeration beside it, which its action is
# given. runtime_c.bzl says what a declaration is, and runtime_rust.bzl what stands
# between the generator and a committed Rust file.

SEAM_CONFORMANCE = json.decode(r"""
{
    "tree": "seam-conformance",
    "committed": true,
    "generations": [
        {
            "documents": ["backends/rust/seam-conformance/documents/stock.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["backends/rust/seam-conformance/documents/label.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["backends/rust/seam-conformance/documents/meter.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["backends/rust/seam-conformance/documents/sender.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["stdlib/link/*.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["stdlib/collection/slot_index.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["stdlib/seam/init_outcome.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["backends/rust/seam-conformance/documents/measure.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["backends/rust/seam-conformance/documents/badge.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/src/generated",
            "outputs": ["{stem}.rs"]
        },
        {
            "documents": ["backends/rust/seam-conformance/documents/badge.scxml"],
            "arguments": ["generate", "{src}", "--language", "c", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/c11/generated",
            "outputs": ["{stem}.h"]
        },
        {
            "documents": ["backends/rust/seam-conformance/documents/tx_slot.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/src/generated",
            "outputs": ["{stem}.rs"],
            "inputs": ["backends/rust/seam-conformance/documents/slot_outcome.scxml"]
        },
        {
            "documents": ["backends/rust/seam-conformance/documents/slot_outcome.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/seam-conformance/src/generated",
            "outputs": ["{stem}.rs"]
        }
    ],
    "indexes": [
        {
            "directory": "backends/rust/seam-conformance/src/generated",
            "file": "mod.rs",
            "header": "// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial\n// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael\n\n//! The seams `documents/stock.scxml`, `documents/label.scxml`,\n//! `documents/meter.scxml`, `documents/sender.scxml`,\n//! `documents/measure.scxml`, `documents/badge.scxml` and\n//! `documents/tx_slot.scxml`, and the seam\n//! `sce:std/link/link_tx` below `documents/sender.scxml` with the\n//! enumerations they import, generated.\n//!\n//! GENERATED -- DO NOT EDIT (tools/codegen/trees/seam-conformance.toml).\n//! Each module is one document; they name one another as siblings\n//! (`super::link_tx`), which is why they share this parent.\n\n",
            "entries": [{"files": "*.rs", "line": "pub mod {module};\n"}]
        }
    ],
    "formats": [
        {"tool": "rustfmt", "directories": ["backends/rust/seam-conformance/src/generated"]}
    ]
}
""")
