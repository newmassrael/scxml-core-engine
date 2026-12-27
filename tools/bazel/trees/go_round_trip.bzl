# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The codecs the Go runtime's round-trip suite reads and writes, each a package, as
# tools/codegen/trees/go-round-trip.toml declares them.
# runtime_c.bzl says what a declaration is. No checkout commits this tree: the
# build that compiles it generates it, and this one builds it as a target.

GO_ROUND_TRIP = json.decode(r"""
{
    "tree": "go-round-trip",
    "committed": false,
    "generations": [
        {
            "documents": [
                "tests/forge/resources/codec_default_marker_arm_a.scxml",
                "tests/forge/resources/codec_default_marker_arm_b.scxml",
                "tests/forge/resources/codec_variant_default_marker.scxml",
                "tests/forge/resources/codec_present_if_basic.scxml",
                "tests/forge/resources/codec_cbor_map.scxml"
            ],
            "arguments": [
                "generate", "{src}",
                "--language", "go",
                "--output-dir", "{out}",
                "--go-module-prefix", "github.com/newmassrael/sce-forge-runtime/round_trip/generated"
            ],
            "place": "backends/go/forge-runtime/round_trip/generated/{stem}",
            "outputs": ["{stem}.go"]
        }
    ]
}
""")
