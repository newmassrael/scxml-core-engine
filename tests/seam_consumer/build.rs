// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Generates the statechart `documents/kiosk.scxml` and the seam
//! `documents/dispenser.scxml` it imports, the statechart
//! `documents/signer.scxml` and the standard seam `sce:std/crypto/mac.scxml`
//! it imports with that seam's record and enumeration, and the statechart
//! `documents/login.scxml` and the standard seam
//! `sce:std/auth/identity.scxml` it imports with that seam's two records and
//! two enumerations, into `OUT_DIR/generated` in one run, in the include
//! form, and declares the modules the run placed in
//! `OUT_DIR/generated.rs` for the crate to include. The seam's named bound
//! `label_max` is given 16, which moves the machine's text and the seam's
//! parameter together. The program is `SCE_CODEGEN`, else `sce-codegen` on
//! `PATH`; Cargo runs this again when the program or anything the run read
//! changes.

fn main() {
    let built = sce_codegen_build::Generation::new()
        .document("documents/kiosk.scxml")
        .document("documents/signer.scxml")
        .document("documents/login.scxml")
        .with_imports()
        .limit("label_max", 16)
        .output_dir("generated")
        .build()
        .unwrap_or_else(|error| panic!("{error}"));
    built
        .write_module_declarations("generated.rs")
        .unwrap_or_else(|error| panic!("{error}"));
}
