// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0158, D5: the texts of two message sets in the languages of a deployment,
// `sce-build/tests/fixtures/message_text/`. The checks are the library's
// (`sce_rust_scenarios::message_text`, which says what each holds), so that the wasm32 module
// runs the same ones under Node and in Chrome (`wasm/run.mjs`, `wasm/page.html`); here each
// is a test of its name.

#[macro_use]
mod checks;

use sce_rust_scenarios::message_text;

checks! {
    message_text::CHECKS;
    the_same_catalog_gives_the_same_text_on_native_and_wasm32,
    one_language_is_chosen_for_every_message_set,
}
