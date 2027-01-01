// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0153, step 4 of its order of work: a machine that holds references
// to blobs, `blob_album` of `sce-build/tests/fixtures/blob_machine/`. The
// checks are the library's (`sce_rust_scenarios::blob`, which says what each
// holds), so that the wasm32 module runs the same ones under Node and in Chrome
// (`wasm/run.mjs`, `wasm/page.html`); here each is a test of its name.

#[macro_use]
mod checks;

use sce_rust_scenarios::blob;

checks! {
    blob::CHECKS;
    a_reference_past_the_bound_of_its_place_is_not_taken,
    an_absent_reference_is_taken,
    a_delivery_that_names_a_blob_past_its_field_is_refused_whole,
}
