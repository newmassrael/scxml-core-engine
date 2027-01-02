// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0158, D7: the order a host shows a list of texts in, held to the test of the root
// collation CLDR publishes. The check is the library's (`sce_rust_scenarios::collation`, which
// says what it holds), so that the wasm32 module runs the same one under Node and in Chrome.

#[macro_use]
mod checks;

use sce_rust_scenarios::collation;

checks! {
    collation::CHECKS;
    every_line_of_the_cldr_collation_test_sorts_after_the_one_before,
}
