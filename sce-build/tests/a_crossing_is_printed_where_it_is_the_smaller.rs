// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust unit's crossing of an arm a build leaves out is printed or its
//! program's words, as the build chooses, and by default the smaller of the
//! two by the size model (docs/adr/0072, amendment of 2026-12-15, section H).
//!
//! The request of `backends/rust/forge-conformance/fixtures` crosses its query
//! arm and its catch-all. Printed, its unit holds a function per routine of the
//! program (`cross_<codec>`) and its decode, its view, its dispatch and its
//! records read a crossed frame by `cross::hold` with the arm's function; as a
//! table, it holds the program's words and reads them by `cross::read`. Either
//! way the unit says the model's two figures. That both read past every frame
//! alike is held by `forge_crossed_arm.rs` and `forge_crossed_arm_by_table.rs`
//! of `sce-forge-conformance`, in both builds.
//!
//! `cargo test -p sce-build --test codecs --
//! a_crossing_is_printed_where_it_is_the_smaller:: --nocapture` prints the figures and each lowering's text of the unit.

use std::path::{Path, PathBuf};

use sce_build::forge::cross_print::CrossLowering;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The directory of the request's fixtures.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../backends/rust/forge-conformance/fixtures")
        .canonicalize()
        .unwrap_or_else(|e| panic!("the fixtures: {e}"))
}

/// The Rust unit of the request, its crossing lowered as `lowering` says,
/// with its view and so its records, as the conformance crate generates it.
fn request(lowering: CrossLowering) -> String {
    let dir = fixtures();
    let text = std::fs::read_to_string(dir.join("codec_crossed_request.scxml"))
        .unwrap_or_else(|e| panic!("read the request: {e}"));
    let output = sce_build::compile_forge_with_imports(
        &text,
        DocumentLabel::symmetric("codec_crossed_request"),
        Language::Rust,
        &dir,
        &ForgeCompileOptions {
            cross_lowering: lowering,
            views: true,
            ..ForgeCompileOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("the request generates for Rust: {e}"));
    output
        .files
        .into_iter()
        .find(|(name, _)| name.ends_with("codec_crossed_request.rs"))
        .map(|(_, code)| code)
        .expect("the request's unit")
}

/// The figures the unit says: bytes printed, and bytes as a table.
fn figures(unit: &str) -> (u64, u64) {
    let said = "the size model (docs/adr/0203) counts ";
    let at = unit
        .find(said)
        .unwrap_or_else(|| panic!("the unit says the model's figures:\n{unit}"));
    let rest = &unit[at + said.len()..];
    let mut numbers = rest
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<u64>().expect("a figure"));
    let printed = numbers.next().expect("the printed figure");
    // "0203" is not after the phrase, so the next number is the table's.
    let table = numbers.next().expect("the table's figure");
    (printed, table)
}

/// Where it turns red: the printed unit keeps the program's words, or a read
/// of a crossed frame goes by the interpreter, or a routine is not printed.
#[test]
fn a_printed_crossing_is_a_function_per_routine_held_by_cross_hold() {
    let unit = request(CrossLowering::Printed);
    assert!(
        !unit.contains("static CODEC_CROSSED_REQUEST_CROSSING"),
        "a printed crossing holds no program's words:\n{unit}"
    );
    for routine in [
        "fn cross_codec_crossed_query(",
        "fn cross_codec_zenoh_ext_entry(",
    ] {
        assert!(unit.contains(routine), "{routine} is printed:\n{unit}");
    }
    assert!(
        unit.contains("::sce_forge_runtime::cross::hold::<_, "),
        "the decode holds a crossed frame by `cross::hold`:\n{unit}"
    );
    assert!(
        unit.contains("self.0.hold_crossed::<_, "),
        "the records hold a crossed record by `hold_crossed`:\n{unit}"
    );
    assert!(
        !unit.contains("::sce_forge_runtime::cross::read::<_, "),
        "no read goes by the interpreter:\n{unit}"
    );
    println!("{unit}");
}

/// Where it turns red: the table unit prints a routine, or reads a crossed
/// frame otherwise than by the interpreter of its program.
#[test]
fn a_table_crossing_is_the_programs_words_read_by_the_interpreter() {
    let unit = request(CrossLowering::Table);
    assert!(
        unit.contains("static CODEC_CROSSED_REQUEST_CROSSING: [u64; "),
        "a table crossing holds the program's words:\n{unit}"
    );
    assert!(
        unit.contains("::sce_forge_runtime::cross::read::<_, "),
        "the decode reads a crossed frame by `cross::read`:\n{unit}"
    );
    assert!(
        !unit.contains("fn cross_codec_"),
        "a table crossing prints no routine:\n{unit}"
    );
    assert!(!unit.contains("cross::hold::<"), "{unit}");
    assert!(
        unit.contains("self.0.cross::<_, "),
        "the records cross a record by the interpreter:\n{unit}"
    );
    println!("{unit}");
}

/// Where it turns red: the default is not the smaller lowering by the
/// figures the unit says, or the two lowerings say other figures.
#[test]
fn the_default_is_the_smaller_by_the_figures_the_unit_says() {
    let printed = request(CrossLowering::Printed);
    let table = request(CrossLowering::Table);
    let chosen = request(CrossLowering::default());
    let (by_print, by_table) = figures(&printed);
    assert_eq!(figures(&table), (by_print, by_table));
    println!(
        "codec_crossed_request: the size model counts {by_print} bytes printed and \
         {by_table} as a table; the units are {} and {} bytes of text",
        printed.len(),
        table.len()
    );
    assert!(
        by_print < by_table,
        "the request's crossing is the smaller printed: {by_print} against {by_table}"
    );
    assert_eq!(chosen, printed, "the default prints the smaller");
}
