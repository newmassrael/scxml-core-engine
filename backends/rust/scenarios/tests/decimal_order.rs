// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0162, step 5 of its order of work: a machine whose events carry
// decimals, `decimal_order` of `sce-build/tests/fixtures/decimal_machine/`. The
// checks are the library's (`sce_rust_scenarios::decimal_order`, which says
// what each holds), so that the wasm32 module runs the same ones under Node and
// in Chrome (`wasm/run.mjs`, `wasm/page.html`); here each is a test of its name.

#[macro_use]
mod checks;

use sce_rust_scenarios::decimal_order;

checks! {
    decimal_order::CHECKS;
    a_decimal_is_read_and_sent_as_its_canonical_text,
    a_delivery_that_spells_a_decimal_another_way_is_refused_whole,
    a_decimal_a_later_revision_added_is_read_at_its_default,
    a_total_past_its_type_is_not_sent,
    a_lifted_record_holds_its_decimals,
    the_data_a_machine_ends_with_holds_canonical_texts,
    a_published_decimal_is_told_as_its_canonical_text,
}
