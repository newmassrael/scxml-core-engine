// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0162, step 4 of its order of work: a machine that computes with
// decimals, `decimal_till` of `sce-build/tests/fixtures/decimal_machine/`. The
// checks are the library's (`sce_rust_scenarios::decimal`, which says what each
// holds), so that the wasm32 module runs the same ones under Node and in Chrome
// (`wasm/run.mjs`, `wasm/page.html`); here each is a test of its name.

#[macro_use]
mod checks;

use sce_rust_scenarios::decimal;

checks! {
    decimal::CHECKS;
    two_and_a_half_percent_of_an_amount_is_rounded_once,
    a_value_on_its_target_is_judged_on_the_target,
    ten_thousand_tenths_sum_to_one_thousand,
    an_algorithm_takes_a_decimal_and_answers_one,
    a_division_by_zero_raises_error_execution,
    an_amount_past_its_type_raises_error_execution,
    a_restored_machine_holds_every_decimal_it_saved,
}
