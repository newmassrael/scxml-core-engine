# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The machine whose methods the JVM's size limit is measured on, as
# tools/codegen/trees/kotlin-method-size.toml declares it.
# runtime_c.bzl says what a declaration is. No checkout commits this tree: the
# build that compiles it generates it, and this one builds it as a target.

KOTLIN_METHOD_SIZE = json.decode(r"""
{
    "tree": "kotlin-method-size",
    "committed": false,
    "generations": [
        {
            "documents": ["backends/kotlin/method-size/fixtures/jvm_method_size_static.scxml"],
            "arguments": [
                "generate", "{src}",
                "-l", "kotlin", "-o", "{out}",
                "--input-root", "backends/kotlin/method-size/fixtures",
                "--kotlin-package-prefix", "com.sce.methodsize"
            ],
            "place": "backends/kotlin/method-size/src/main/kotlin/com/sce/methodsize/jvm_method_size_static",
            "outputs": ["{stem}Sm.kt"]
        }
    ]
}
""")
