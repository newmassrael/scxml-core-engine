# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The documents of this checkout that a document of a generated tree imports, by its
# own `src` or through a document it imports (docs/adr/0237, step b). A generation
# reads them, so `sce_trees` gives them to its action. An import of `sce:std/...` is
# no file of the checkout to a generation: the generator carries its own copy.
#
# What a document imports is the same for every tree generated from it, in whatever
# language, so it stands here once and in no declaration of tools/bazel/trees. A
# declaration's `inputs` are what its arguments name beside the document.
#
# Each row is a document and the glob patterns of what it imports. A document with no
# row imports none. The text is JSON for the reason trees/runtime_c.bzl gives, and
# sce-build/tests/the_bazel_trial_declares_what_the_generator_writes.rs holds each row
# to what the generator reads.

DOCUMENT_IMPORTS = json.decode(r"""
{
    "backends/rust/seam-conformance/documents/tx_slot.scxml": [
        "backends/rust/seam-conformance/documents/slot_outcome.scxml"
    ],
    "sce-specs/machines/import_life/import_life.scxml": [
        "sce-specs/machines/import_life/enum_*.scxml",
        "sce-specs/machines/import_life/schema_*.scxml"
    ],
    "sce-specs/machines/request_life/request_life.scxml": [
        "sce-specs/machines/request_life/enum_*.scxml",
        "sce-specs/machines/request_life/schema_*.scxml"
    ],
    "stdlib/mesh/causal_admit.scxml": [
        "stdlib/mesh/causal_admission.scxml",
        "stdlib/mesh/causal_entry.scxml"
    ],
    "stdlib/mesh/causal_cut.scxml": [
        "stdlib/mesh/causal_entry.scxml",
        "stdlib/mesh/causal_known.scxml",
        "stdlib/mesh/envelope_id.scxml"
    ],
    "stdlib/mesh/causal_lacks.scxml": [
        "stdlib/mesh/causal_entry.scxml"
    ],
    "stdlib/mesh/causal_partner.scxml": [
        "stdlib/mesh/envelope_id.scxml"
    ],
    "stdlib/mesh/causal_raise.scxml": [
        "stdlib/mesh/causal_entry.scxml"
    ],
    "stdlib/mesh/dedup_admit.scxml": [
        "stdlib/mesh/envelope_id.scxml"
    ],
    "stdlib/mesh/dedup_holds.scxml": [
        "stdlib/mesh/envelope_id.scxml"
    ],
    "stdlib/mesh/envelope.scxml": [
        "stdlib/mesh/causal_entry.scxml",
        "stdlib/mesh/pattern_kind.scxml",
        "stdlib/mesh/payload_codec.scxml",
        "stdlib/mesh/rpc_status.scxml"
    ],
    "stdlib/mesh/link_frame.scxml": [
        "stdlib/mesh/link_version.scxml"
    ],
    "stdlib/mesh/ordering_drain.scxml": [
        "stdlib/mesh/ordering_slot.scxml"
    ],
    "stdlib/mesh/ordering_gap_end.scxml": [
        "stdlib/mesh/ordering_slot.scxml"
    ],
    "stdlib/mesh/ordering_hold.scxml": [
        "stdlib/mesh/ordering_slot.scxml"
    ],
    "stdlib/mesh/ordering_prune.scxml": [
        "stdlib/mesh/ordering_slot.scxml"
    ],
    "stdlib/mesh/value_end.scxml": [
        "stdlib/mesh/value_end_reason.scxml"
    ],
    "stdlib/mesh/value_reset.scxml": [
        "stdlib/mesh/value_page.scxml"
    ],
    "stdlib/rate/gcra_admit.scxml": [
        "stdlib/rate/gcra_decision.scxml"
    ],
    "tests/forge/resources/codec_variant_default_marker.scxml": [
        "tests/forge/resources/codec_default_marker_arm_a.scxml",
        "tests/forge/resources/codec_default_marker_arm_b.scxml"
    ]
}
""")
