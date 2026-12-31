// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0162, step 5 of its order of work: a machine whose host answers with
// decimals, `decimal_quote` of `sce-build/tests/fixtures/decimal_machine/`. The
// checks are the library's (`sce_rust_scenarios::decimal_quote`, which says
// what each holds), so that the wasm32 module runs the same ones under Node and
// in Chrome (`wasm/run.mjs`, `wasm/page.html`); here each is a test of its name.

#[macro_use]
mod checks;

use sce_rust_scenarios::decimal_quote;

checks! {
    decimal_quote::CHECKS;
    a_host_completes_an_invocation_with_decimals,
    a_completion_that_spells_a_decimal_another_way_is_refused_whole,
}
