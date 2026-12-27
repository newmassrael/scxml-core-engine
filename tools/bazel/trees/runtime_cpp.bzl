# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The C++ engines' generated headers, as tools/codegen/trees/runtime-cpp.toml
# declares them. The generator formats the C++ it writes itself, with clang-format
# of its one major, so each generation is given that tool (`tools`): the program
# the module pins. runtime_c.bzl says what a declaration is.

RUNTIME_CPP = json.decode(r"""
{
    "tree": "runtime-cpp",
    "committed": true,
    "generations": [
        {
            "documents": ["stdlib/engine/*.scxml"],
            "arguments": ["generate", "{src}", "--language", "cpp", "--output-dir", "{out}"],
            "place": "sce/include/generated",
            "outputs": ["{stem}.h"],
            "tools": ["clang-format"]
        }
    ]
}
""")
