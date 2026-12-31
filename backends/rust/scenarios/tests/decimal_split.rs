// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0162, D10: a machine that hands decimals to the child it starts,
// `decimal_split` of `sce-build/tests/fixtures/decimal_machine/`. The checks are
// the library's (`sce_rust_scenarios::decimal_split`, which says what each holds),
// so that the wasm32 module runs the same ones under Node and in Chrome
// (`wasm/run.mjs`, `wasm/page.html`); here each is a test of its name.

#[macro_use]
mod checks;

use sce_rust_scenarios::decimal_split;

checks! {
    decimal_split::CHECKS;
    a_child_is_handed_decimals_and_answers_with_them,
    a_decimal_past_the_childs_variable_is_not_handed,
    a_configuration_that_spells_a_decimal_another_way_is_refused,
}
