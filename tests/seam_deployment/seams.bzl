# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# What the actions of this deployment's verdict read (docs/adr/0238, order step 4):
# for the declaration of seams.json and for each body, the files of its unit as
# `sce-codegen formal seams --list-units` names them. The test
# sce-build/tests/a_deployments_verdict_is_given_what_its_units_name.rs holds the two
# to each other. A generated interface is a file of this package like any other, and
# `of_sce` is what a body reads of the module `sce`.

SEAMS = json.decode(r"""
{
    "manifest": "seams.json",
    "declaration": [
        "counter/counter.c",
        "counter/generated/counter.h",
        "documents/counter.scxml",
        "documents/till.scxml",
        "till/Cargo.toml",
        "till/src/drawer.rs",
        "till/src/generated/till.rs"
    ],
    "bodies": {
        "counter": {
            "unit": "c11/counter/counter.c [counter]",
            "files": [
                "counter/counter.c",
                "counter/counter_body.h",
                "counter/generated/counter.h",
                "documents/counter.scxml"
            ],
            "of_sce": ["@sce//:c_seam_headers"]
        },
        "till": {
            "unit": "rust/till/src/drawer.rs [Drawer]",
            "files": [
                "documents/till.scxml",
                "till/Cargo.toml",
                "till/src/drawer.rs",
                "till/src/generated/till.rs",
                "till/src/lib.rs"
            ],
            "of_sce": []
        }
    }
}
""")
