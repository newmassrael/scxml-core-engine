# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The Python engine runtime's generated modules and the `__init__.py` that makes a
# package of them, as tools/codegen/trees/runtime-python.toml declares them. The
# index names no module: each is imported by its own name. runtime_c.bzl says what
# a declaration is.

RUNTIME_PYTHON = json.decode(r"""
{
    "tree": "runtime-python",
    "committed": true,
    "generations": [
        {
            "documents": ["stdlib/engine/*.scxml"],
            "arguments": ["generate", "{src}", "--language", "python", "--output-dir", "{out}"],
            "place": "backends/python/runtime/sce_runtime/generated",
            "outputs": ["{stem}.py"]
        }
    ],
    "indexes": [
        {
            "directory": "backends/python/runtime/sce_runtime/generated",
            "file": "__init__.py",
            "header": "# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial\n# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael\n\"\"\"The standard engine documents (`sce:std/engine`), generated.\n\nGENERATED -- DO NOT EDIT (tools/codegen/trees/runtime-python.toml).\nThe reasons an engine raises `error.execution` and `error.communication` for\n(docs/adr/0106 #111). Each module is one document.\"\"\"\n"
        }
    ]
}
""")
