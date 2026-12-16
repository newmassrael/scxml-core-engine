// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A number the tables of a machine hold that differs across the builds of a
//! product line is one constant expression over the features, and the machine
//! for every build compiles, in each build, to the tables that build's variant
//! generates alone (docs/adr/0234).
//!
//! `tests/product_line/ledger.scxml` has four features none of which requires
//! another, so sixteen builds, and an element under a condition before most
//! rows, so most numbers its rows hold differ between builds. `build.rs`
//! compiles its machine for every build once for each build, rustc resolving
//! every `#[cfg]` and `cfg!` of it, beside the machine each build generates
//! alone, which is what the output for every build compiled to in that build
//! before the numbers were written once (docs/adr/0057 §9 checks each build's
//! resolved text to be that machine's, token for token).

use std::collections::BTreeSet;

use sce_feature_conformance::{ledger_worlds, LEDGER_GATES};

/// The machine for every build, as `sce-codegen generate` writes it.
const LIFTED: &str = include_str!(concat!(env!("OUT_DIR"), "/ledger_lifted.txt"));

/// The machine of the build that turns every feature on, which holds every
/// element of the document.
const LARGEST: &str = include_str!(concat!(env!("OUT_DIR"), "/ledger_largest.txt"));

/// In every build, the tables the machine for every build compiles to are, as
/// `{:#?}` prints them, the tables of the machine that build generates alone.
#[test]
fn every_build_compiles_the_tables_its_own_machine_holds() {
    let worlds = ledger_worlds();
    assert_eq!(
        worlds.len(),
        16,
        "four independent features make sixteen builds"
    );
    for (features, lifted, alone) in &worlds {
        assert_eq!(
            lifted, alone,
            "the build with [{features}] compiles the machine for every build to other tables than its own"
        );
    }
    // Held to something: every build's tables are its own, so a number written
    // once in the output is a different number in some builds.
    let distinct: BTreeSet<&String> = worlds.iter().map(|(_, _, alone)| alone).collect();
    assert_eq!(
        distinct.len(),
        worlds.len(),
        "two builds of the fixture generate the same tables"
    );
}

/// The output for every build grows with the elements the document gates and
/// not with its builds: it is no longer than the machine that holds every
/// element, the build with every feature on, and four lines for each condition
/// the document writes (docs/adr/0234, the acceptance).
#[test]
fn the_output_for_every_build_is_its_largest_variant_and_a_few_lines_for_each_condition() {
    let (lines, largest) = (LIFTED.lines().count(), LARGEST.lines().count());
    let bound = largest + 4 * LEDGER_GATES;
    // The measure docs/adr/0234 records, printed where the run is read.
    println!(
        "ledger.scxml: the machine for every build is {lines} lines and {} bytes; the largest \
         variant is {largest} lines and {} bytes",
        LIFTED.len(),
        LARGEST.len()
    );
    assert!(
        lines <= bound,
        "the machine for every build is {lines} lines and {} bytes; the largest variant is \
         {largest} lines and {} bytes, so at most {bound} lines are allowed for its {LEDGER_GATES} \
         conditions",
        LIFTED.len(),
        LARGEST.len()
    );
}
