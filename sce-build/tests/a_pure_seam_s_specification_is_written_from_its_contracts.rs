// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The Verus specification of an implementation of a pure seam is written
//! from the seam's contracts (docs/adr/0170, D4, and the amendment in order
//! step 7).
//!
//! # What is held
//!
//! - Each operation is a function of its parameters, its `requires` and its
//!   `ensures` the seam's clauses with every integer read as Verus's `int`,
//!   its body the block the implementation's file writes, each parameter
//!   bound first to the pattern the implementation binds it by.
//! - The expression language's quotient and remainder, truncated toward
//!   zero, are the specification's own functions, not Verus's division.
//! - A seam that is not pure, a value other than a truth value or a
//!   fixed-width integer, an operation the body does not give or gives with
//!   other parameters, and a name Verus's syntax takes are refused by name.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sce_build::forge::generator::{VerusOperation, VerusTarget};
use sce_build::{seam_verus_file, ForgeCompileOptions};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The pure seam of the repository, which `Ruler` implements.
fn measure() -> PathBuf {
    repo_root().join("backends/rust/seam-conformance/documents/measure.scxml")
}

/// The body `body` of `operations`, each a method name, its patterns and its
/// block.
fn target(body: &str, operations: &[(&str, &[&str], &str)]) -> VerusTarget {
    VerusTarget {
        body: body.to_string(),
        operations: operations
            .iter()
            .map(|(name, patterns, block)| {
                (
                    (*name).to_string(),
                    VerusOperation {
                        patterns: patterns.iter().map(|p| (*p).to_string()).collect(),
                        block: (*block).to_string(),
                    },
                )
            })
            .collect::<BTreeMap<_, _>>(),
    }
}

/// `Ruler` as its file writes it.
fn ruler() -> VerusTarget {
    target(
        "Ruler",
        &[
            ("span", &["low", "high"], "{ high - low }"),
            ("total", &["a", "b"], "{ a as u16 + b as u16 }"),
        ],
    )
}

/// The specification of `target` for the seam at `path`, or the refusal.
fn specification(path: &Path, target: &VerusTarget) -> Result<String, String> {
    seam_verus_file(path, &[], &ForgeCompileOptions::default(), target)
        .map_err(|e| e.error.to_string())
        .map(|written| written.expect("the document is a seam"))
}

/// Assert that `text` holds each of `lines`.
fn holds(text: &str, lines: &[&str]) {
    for line in lines {
        assert!(text.contains(line), "missing `{line}` in:\n{text}");
    }
}

/// The pure seam `probe` of `body` in a directory of its own, importing the
/// standard enumeration a case may name; the directory lives as long as the
/// path is read.
fn probe(body: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join("probe.scxml");
    std::fs::write(
        &path,
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="probe">
  <sce:import kind="enum" src="sce:std/link/tx_result.scxml" as="tx_result"/>
{body}
</scxml>
"#
        ),
    )
    .expect("write the seam");
    (dir, path)
}

/// Turns red if a clause of `measure` is not its function's `requires` or
/// `ensures` with each integer read as `int` (`Shape::read` of the Verus
/// dialect in seam_contract.rs), or a block is not the body's, after its
/// parameters are bound to the body's patterns.
#[test]
fn each_operation_of_measure_is_its_contract_over_the_body_s_block() {
    let written = specification(&measure(), &ruler()).expect("measure is pure");
    holds(
        &written,
        &[
            "use vstd::prelude::*;",
            "verus! {",
            "pub open spec fn sce_quot(a: int, b: int) -> int {",
            "pub open spec fn sce_rem(a: int, b: int) -> int {",
            "pub fn span(low: u16, high: u16) -> (result: u16)\n    \
             requires\n        ((low as int) <= (high as int)),\n    \
             ensures\n        ((result as int) == ((high as int) - (low as int))),\n{\n    \
             let low = low;\n    let high = high;\n    { high - low }\n}\n",
            "pub fn total(a: u8, b: u8) -> (result: u16)\n    \
             ensures\n        ((result as int) == ((a as int) + (b as int))),\n{\n    \
             let a = a;\n    let b = b;\n    { a as u16 + b as u16 }\n}\n",
            "} // verus!",
        ],
    );
}

/// Turns red if a parameter is bound by the seam's name where the body binds
/// it by its own pattern, so the block reads a name the specification never
/// binds.
#[test]
fn each_parameter_is_bound_to_the_pattern_the_body_binds_it_by() {
    let written = specification(
        &measure(),
        &target(
            "Ruler",
            &[
                ("span", &["from", "to"], "{ to - from }"),
                ("total", &["a", "_b"], "{ a as u16 }"),
            ],
        ),
    )
    .expect("measure is pure");
    holds(
        &written,
        &[
            "    let from = low;\n    let to = high;\n    { to - from }\n}",
            "    let a = a;\n    let _b = b;\n    { a as u16 }\n}",
        ],
    );
}

/// Turns red if a quotient or a remainder is written as Verus's `/` or `%`
/// of its integers, which floor where the expression language truncates.
#[test]
fn a_quotient_and_a_remainder_are_the_specification_s_own() {
    let (_dir, path) = probe(
        r#"  <sce:operation name="quotient" result="int16">
    <sce:param name="a" type="int16"/>
    <sce:param name="b" type="int16"/>
    <sce:require cond="b !== 0"/>
    <sce:ensure cond="result === a / b"/>
  </sce:operation>
  <sce:operation name="remainder" result="int16">
    <sce:param name="a" type="int16"/>
    <sce:param name="b" type="int16"/>
    <sce:require cond="b !== 0"/>
    <sce:ensure cond="result === a % b"/>
  </sce:operation>"#,
    );
    let written = specification(
        &path,
        &target(
            "Probe",
            &[
                ("quotient", &["a", "b"], "{ a / b }"),
                ("remainder", &["a", "b"], "{ a % b }"),
            ],
        ),
    )
    .expect("the probe is pure");
    holds(
        &written,
        &[
            "pub fn quotient(a: i16, b: i16) -> (result: i16)",
            "        ((b as int) != (0 as int)),",
            "        ((result as int) == sce_quot((a as int), (b as int))),",
            "        ((result as int) == sce_rem((a as int), (b as int))),",
        ],
    );
}

/// Turns red if a seam with a world, whose body is no function of its
/// arguments, is given a specification (`SeamModel::is_pure`).
#[test]
fn a_seam_that_is_not_pure_is_refused() {
    let stock = repo_root().join("backends/rust/seam-conformance/documents/stock.scxml");
    let refused = specification(
        &stock,
        &target(
            "ShelfStock",
            &[
                ("reserve", &["wanted"], "{ wanted }"),
                ("restock", &["count"], "{}"),
            ],
        ),
    )
    .expect_err("stock has a world");
    assert!(
        refused.contains("seam 'stock': a Verus specification is written of a pure seam alone"),
        "{refused}"
    );
}

/// Turns red if a byte string, an enumeration, a value that may be absent or a
/// list of a count (docs/adr/0170, the amendment for a value that may be
/// absent, item 5) reaches the specification, where it has no translation,
/// instead of being refused by name (`kind` in `seam_verus`).
#[test]
fn a_value_other_than_a_truth_value_or_an_integer_is_refused_by_name() {
    for (body, named) in [
        (
            r#"  <sce:operation name="tx">
    <sce:param name="frame" type="bytes[16]"/>
  </sce:operation>"#,
            "the parameter `frame` of the operation `tx` is a byte string",
        ),
        (
            r#"  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="count" type="uint8"/>
  </sce:operation>"#,
            "the result of the operation `tx` is an enumeration",
        ),
        (
            r#"  <sce:operation name="tx">
    <sce:param name="age" type="optional&lt;uint8&gt;"/>
  </sce:operation>"#,
            "the parameter `age` of the operation `tx` is a value that may be absent",
        ),
        (
            r#"  <sce:operation name="tx">
    <sce:param name="codes" type="list&lt;uint8&gt;[4]"/>
  </sce:operation>"#,
            "the parameter `codes` of the operation `tx` is a list",
        ),
    ] {
        let (_dir, path) = probe(body);
        let refused =
            specification(&path, &target("Probe", &[("tx", &["x"], "{}")])).expect_err(named);
        assert!(refused.contains(named), "{refused}");
    }
}

/// Turns red if an operation the body does not give, or gives with another
/// number of parameters, is written with a block of nothing.
#[test]
fn an_operation_the_body_does_not_give_as_declared_is_refused() {
    let missing = specification(
        &measure(),
        &target("Ruler", &[("span", &["low", "high"], "{ high - low }")]),
    )
    .expect_err("total is missing");
    assert!(
        missing.contains("the operation `total`: `Ruler` gives no method `total` to verify"),
        "{missing}"
    );
    let short = specification(
        &measure(),
        &target(
            "Ruler",
            &[
                ("span", &["low"], "{ low }"),
                ("total", &["a", "b"], "{ a as u16 + b as u16 }"),
            ],
        ),
    )
    .expect_err("span binds one parameter");
    assert!(
        short.contains(
            "the operation `span`: `Ruler` binds 1 parameters after its world, and the seam \
             declares 2"
        ),
        "{short}"
    );
}

/// Turns red if a name of the seam that Verus's syntax takes is written into
/// the specification, where Verus would read it as its own word.
#[test]
fn a_name_verus_s_syntax_takes_is_refused() {
    let (_dir, path) = probe(
        r#"  <sce:operation name="tx" result="uint8">
    <sce:param name="ghost" type="uint8"/>
  </sce:operation>"#,
    );
    let refused = specification(&path, &target("Probe", &[("tx", &["ghost"], "{ ghost }")]))
        .expect_err("ghost is Verus's");
    assert!(
        refused.contains("`ghost`, a word Verus's syntax takes"),
        "{refused}"
    );
}
