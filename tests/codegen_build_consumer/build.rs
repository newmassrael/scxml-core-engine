// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Generates two sets into `OUT_DIR`, in the include form, and declares the
//! modules each placed for the crate to include:
//!
//! - `time`: the standard algorithm `days_in_month` and the `is_leap_year` it
//!   imports, declared in `OUT_DIR/time.rs`;
//! - `codecs`: the crate's own documents, a codec, an algorithm that returns
//!   a byte string and an enumeration, with the tests their
//!   `<sce:test-vector>` rows are generated into, declared in
//!   `OUT_DIR/codecs.rs`, each unit's tests `#[cfg(test)]` beside it.
//!
//! The program is `SCE_CODEGEN`, else `sce-codegen` on `PATH`; Cargo runs
//! this again when the program or anything a run read changes.

fn main() {
    let time = sce_codegen_build::Generation::new()
        .document("sce:std/time/days_in_month.scxml")
        .with_imports()
        .output_dir("time")
        .build()
        .unwrap_or_else(|error| panic!("{error}"));
    time.write_module_declarations("time.rs")
        .unwrap_or_else(|error| panic!("{error}"));

    let codecs = sce_codegen_build::Generation::new()
        .documents([
            "documents/packet.scxml",
            "documents/squeeze.scxml",
            "documents/packet_kind.scxml",
        ])
        .with_imports()
        .test_vectors()
        .output_dir("codecs")
        .build()
        .unwrap_or_else(|error| panic!("{error}"));
    codecs
        .write_module_declarations("codecs.rs")
        .unwrap_or_else(|error| panic!("{error}"));
}
