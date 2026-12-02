// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A C11 `sce-static` machine computes a `<send>`'s delay in milliseconds
//! where the send runs (docs/adr/0134, decision 1, as amended for C11): an
//! integer joined to the unit it counts from the integer, by the sign of its
//! type, and any other delay from its text, read by the one reader. A count the
//! build proves always a time keeps its lease in the compiled class, as it does
//! on Rust (docs/adr/0168, stage 2), and one it cannot prove keeps it out.
//!
//! What the machines do at run time is held by
//! `backends/c/tests/unit/delay_count_test.c` (the count's answer is the
//! text's), the scenario `static_send_delay.json` replayed by
//! `backends/c/tests/integration/test_static_scalars.c`, and
//! `backends/c/tests/integration/test_a_compiled_machine_runs_as_its_engine_does.c`.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{compile_scxml_lang_typed, find_template_dir_for};

/// Every file of the C11 machine of `path`, one after the other.
fn machine(path: &Path) -> String {
    let language = Language::C11;
    let output = compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &find_template_dir_for(language),
        language,
    )
    .unwrap_or_else(|e| panic!("C11 generates {}: {e:?}", path.display()));
    output
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
}

/// A document of `tests/integration/static_class`.
fn static_class(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/integration/static_class")
        .join(format!("{name}.scxml"))
}

/// The two leases whose delay the build proves a time are of the compiled
/// class, and their sends compute the count of an unsigned input. Red if the
/// C11 target stops computing the milliseconds (`CTarget::computes_delay_ms`),
/// which leaves the delay a text the build cannot prove.
#[test]
fn a_lease_whose_delay_is_proven_a_time_is_of_the_compiled_class() {
    for (name, form) in [
        (
            "lease_keeper",
            "LEASE_KEEPER_FORM SCE_MACHINE_FORM_COMPILED",
        ),
        (
            "lease_ranged",
            "LEASE_RANGED_FORM SCE_MACHINE_FORM_COMPILED",
        ),
    ] {
        let code = machine(&static_class(name));
        assert!(code.contains(form), "{name}: `{form}` in:\n{code}");
        assert!(
            code.contains("sce_delay_of_unsigned_count("),
            "{name}: the delay is computed from its count:\n{code}"
        );
    }
}

/// The same lease over a count the build cannot bound, or over an input with
/// no declared range, is printed over its tables alone, as on Rust. Red if the
/// class takes a delay that can be no time.
#[test]
fn a_lease_whose_delay_is_not_proven_a_time_stays_its_tables() {
    for (name, form) in [
        (
            "lease_unproven",
            "LEASE_UNPROVEN_FORM SCE_MACHINE_FORM_TABLES",
        ),
        (
            "lease_unranged",
            "LEASE_UNRANGED_FORM SCE_MACHINE_FORM_TABLES",
        ),
    ] {
        let code = machine(&static_class(name));
        assert!(code.contains(form), "{name}: `{form}` in:\n{code}");
    }
}

/// `wait + 'ms'` is computed from `wait`, a `uint32`, and `'soon'` is read as
/// the text it is. Red if either is spelled another way.
#[test]
fn a_count_is_computed_and_any_other_delay_is_read_as_its_text() {
    let code = machine(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/static_datamodel/static_send_delay.scxml"),
    );
    for spelled in [
        "sce_delay_of_unsigned_count(",
        ", SCE_DELAY_UNIT_MS)",
        "sce_delay_of_text(",
        "const sce_delay_ms_t _send_delay = ",
    ] {
        assert!(code.contains(spelled), "`{spelled}` in:\n{code}");
    }
}
