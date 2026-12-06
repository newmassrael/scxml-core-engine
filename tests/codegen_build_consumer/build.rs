// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Generates the standard algorithm `days_in_month` and the `is_leap_year`
//! it imports into `OUT_DIR/time`, in the include form, and declares the
//! modules the run placed in `OUT_DIR/time.rs` for the crate to include.
//! The program is `SCE_CODEGEN`, else `sce-codegen` on `PATH`; Cargo runs
//! this again when the program or anything the run read changes.

fn main() {
    let built = sce_codegen_build::Generation::new()
        .document("sce:std/time/days_in_month.scxml")
        .with_imports()
        .output_dir("time")
        .build()
        .unwrap_or_else(|error| panic!("{error}"));
    built
        .write_module_declarations("time.rs")
        .unwrap_or_else(|error| panic!("{error}"));
}
