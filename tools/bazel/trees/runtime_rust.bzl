# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Rust engine runtime's generated modules and the `mod.rs` that names them, as
# tools/codegen/trees/runtime-rust.toml declares them. The first tree a formatter
# runs over: each file is written unformatted and then formatted by the rustfmt of
# the release the module pins. The committed files are of the runtime crate's own
# package, which exports them. runtime_c.bzl says what a declaration is.

RUNTIME_RUST = json.decode(r"""
{
    "tree": "runtime-rust",
    "committed": true,
    "packages": ["backends/rust/runtime"],
    "generations": [
        {
            "documents": ["stdlib/engine/*.scxml"],
            "arguments": ["generate", "{src}", "--language", "rust", "--output-dir", "{out}"],
            "place": "backends/rust/runtime/generated",
            "outputs": ["{stem}.rs"]
        }
    ],
    "indexes": [
        {
            "directory": "backends/rust/runtime/generated",
            "file": "mod.rs",
            "header": "// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial\n// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael\n\n//! The standard engine documents (`sce:std/engine`), generated.\n//!\n//! GENERATED -- DO NOT EDIT (tools/codegen/trees/runtime-rust.toml).\n//! Each module is one document.\n\n",
            "entries": [{"files": "*.rs", "line": "pub mod {module};\n"}]
        }
    ],
    "formats": [
        {"tool": "rustfmt", "directories": ["backends/rust/runtime/generated"]}
    ]
}
""")
