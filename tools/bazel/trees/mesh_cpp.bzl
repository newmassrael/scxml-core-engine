# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The C++ Mesh library's generated headers, as tools/codegen/trees/mesh-cpp.toml
# declares them: the standard Mesh documents its sources include, formatted by the
# generator with the clang-format it is given.
# runtime_c.bzl says what a declaration is. No checkout commits this tree: the
# build that compiles it generates it, and this one builds it as a target.

MESH_CPP = json.decode(r"""
{
    "tree": "mesh-cpp",
    "committed": false,
    "generations": [
        {
            "documents": [
                "stdlib/mesh/envelope.scxml",
                "stdlib/mesh/causal_entry.scxml",
                "stdlib/mesh/pattern_kind.scxml",
                "stdlib/mesh/payload_codec.scxml",
                "stdlib/mesh/rpc_status.scxml",
                "stdlib/mesh/causal_admission.scxml",
                "stdlib/mesh/causal_admit.scxml",
                "stdlib/mesh/causal_cut.scxml",
                "stdlib/mesh/causal_known.scxml",
                "stdlib/mesh/causal_lacks.scxml",
                "stdlib/mesh/causal_partner.scxml",
                "stdlib/mesh/causal_raise.scxml",
                "stdlib/mesh/envelope_id.scxml"
            ],
            "arguments": [
                "generate", "{src}", "--language", "cpp", "--output-dir", "{out}"
            ],
            "place": "sce/src/mesh/generated",
            "outputs": ["{stem}.h"],
            "tools": ["clang-format"]
        }
    ]
}
""")
