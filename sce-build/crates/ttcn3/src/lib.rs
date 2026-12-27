// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// sce-gen-ttcn3 — the generator's export of a test suite to TTCN-3
// (docs/adr/0245). It stands on the emitter, whose names and the core's its root
// brings in, so a path `crate::forge::x` of the export names what it names there. The
// library `sce-build` gives it on as `sce_build::ttcn3_export`.

// This is an internal crate of the generator, and its documentation is built with
// `--document-private-items`: a link to a private item is navigation its
// readers follow, not a broken link. The package takes its lints from the
// workspace (`[lints] workspace = true`), so this attribute is the one place
// the crate can say so.
#![allow(rustdoc::private_intra_doc_links)]

use sce_gen_emit::*;

// The TTCN-3 export of a test suite (docs/adr/0091, docs/SCE_TEST_PROFILE.md
// §9.5): a translation of the documents of the test profile into TTCN-3
// modules, which is not a backend.
pub mod ttcn3_export;
