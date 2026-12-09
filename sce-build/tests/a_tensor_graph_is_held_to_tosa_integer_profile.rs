// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The `tensor-graph` kind (docs/adr/0177, D2 to D5 and D9): a document read
//! as its profile, its ports and its operators, the extensions it requires
//! read from its types and rounding modes, every refusal of what one document
//! decides by its code, each operator held to its check in the reference
//! evaluator, each operator's REQUIREs held over the graph's domain, a
//! constant's file held to its digest, and every backend's refusal to generate
//! one by name.
//!
//! What a document states alone is judged on inline documents; a constant
//! read from a file is judged on the files under
//! `sce-build/tests/fixtures/tensor_graph/`.

use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::{self, EmitOutcome};
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, GenerateError, Located, ValidationError};
use sce_build::forge::model::{
    ForgeDocument, ForgeKind, ParsedForge, RuntimeDep, TensorArgumentValue, TensorConstant,
    TensorDomain, TensorGraphModel,
};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::tensor_graph;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

/// The SHA-256 of `four_bytes.i8`, the four bytes `abcd`.
const FOUR_BYTES_SHA256: &str = "88d4266fd4e6338d13b845fcf289579d209c897823b9217da3e161936f031589";

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tensor_graph")
}

fn kind_example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("kind-examples/tensor-graph.scxml")
}

/// A tensor graph of the profile `profile`, the `<data>` elements `ports`
/// and the operators `ops`.
fn graph_of(profile: &str, ports: &str, ops: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="tensor-graph" name="probe" sce:tosa-profile="{profile}">
  <datamodel>
{ports}
  </datamodel>
{ops}
</scxml>"#
    )
}

/// A port of the graph: `<data>` of `direction`, `dtype` and `shape`.
fn port(id: &str, direction: &str, dtype: &str, shape: &str) -> String {
    format!(
        r#"    <data id="{id}" sce:direction="{direction}" sce:type="tensor" sce:dtype="{dtype}" sce:shape="{shape}"/>"#
    )
}

/// An input of the graph whose domain the `<sce:requires>` of the attributes
/// `requires` narrows.
fn input_requiring(id: &str, dtype: &str, shape: &str, requires: &str) -> String {
    format!(
        r#"    <data id="{id}" sce:direction="in" sce:type="tensor" sce:dtype="{dtype}" sce:shape="{shape}">
      <sce:requires {requires}/>
    </data>"#
    )
}

/// A PRO-INT graph of an `i8_t` input `x` and output `y` of `[1, 4]` and
/// the operators `ops`.
fn graph(ops: &str) -> String {
    let ports = [
        port("x", "in", "i8_t", "[1, 4]"),
        port("y", "out", "i8_t", "[1, 4]"),
    ]
    .join("\n");
    graph_of("PRO-INT", &ports, ops)
}

/// The operator that computes `y` from `x` in [`graph`].
const CLAMP_Y: &str = r#"  <sce:op operator="CLAMP" output="y" dtype="i8_t" shape="[1, 4]" input="x" min_val="-10" max_val="10"/>"#;

fn parsed(text: &str) -> ParsedForge {
    parse_forge_with_imports(text, LABEL)
        .unwrap_or_else(|e| panic!("the graph is read: {e:?}"))
        .expect("a forge document")
}

fn model(parsed: &ParsedForge) -> &TensorGraphModel {
    match &parsed.document {
        ForgeDocument::TensorGraph(model) => model,
        other => panic!("expected a tensor graph, got {:?}", other.kind()),
    }
}

/// The refusal of `text` where it is read.
fn refused(text: &str) -> Located<ForgeError> {
    parse_forge_with_imports(text, LABEL).expect_err("the document is refused")
}

/// What the build asks of `text` once it is read, its files resolved
/// against the fixtures ([`tensor_graph::check`]).
fn checked(text: &str) -> Result<(), Located<ForgeError>> {
    tensor_graph::check(&parsed(text), &fixture_dir(), LABEL.diagnostic_label)
}

fn code_of(error: &ForgeError) -> DiagnosticCode {
    error.to_diagnostics()[0].code
}

fn validation(error: ForgeError) -> ValidationError {
    match error {
        ForgeError::Validation(v) => *v,
        other => panic!("expected a validation error, got {other:?}"),
    }
}

/// The 1-based row of `text` that holds `needle`.
fn row_of(text: &str, needle: &str) -> Option<u32> {
    text.lines()
        .position(|line| line.contains(needle))
        .map(|at| u32::try_from(at + 1).expect("a row fits a u32"))
}

// ── The kind ───────────────────────────────────────────────────────────────

#[test]
fn the_kind_tensor_graph_is_known() {
    assert_eq!(
        ForgeKind::from_attr("tensor-graph"),
        Some(ForgeKind::TensorGraph)
    );
    assert_eq!(ForgeKind::TensorGraph.as_attr(), "tensor-graph");
    assert_eq!(ForgeKind::TensorGraph.to_string(), "tensor-graph");
    assert!(ForgeKind::ALL_ATTR_NAMES.contains(&"tensor-graph"));
    assert!(ForgeKind::TensorGraph.is_supported());
    assert!(!ForgeKind::TensorGraph.needs_instance());
    assert_eq!(ForgeKind::TensorGraph.max_runtime_dep(), RuntimeDep::None);
}

#[test]
fn the_kind_example_is_read_as_its_ports_its_operators_and_its_constants() {
    let text = std::fs::read_to_string(kind_example()).expect("the example reads");
    let parsed = parsed(&text);
    let graph = model(&parsed);
    assert_eq!(graph.profile, "PRO-INT");
    assert!(graph.extensions.is_empty(), "{:?}", graph.extensions);
    let ports =
        |ports: &[sce_build::forge::model::TensorPort]| -> Vec<(String, String, Vec<usize>)> {
            ports
                .iter()
                .map(|p| (p.name.clone(), p.dtype.clone(), p.shape.clone()))
                .collect()
        };
    assert_eq!(
        ports(&graph.inputs),
        [("features".to_string(), "i8_t".to_string(), vec![1, 1, 4])]
    );
    assert_eq!(
        ports(&graph.outputs),
        [("gesture".to_string(), "i32_t".to_string(), vec![1, 1])]
    );
    let operators: Vec<&str> = graph.ops.iter().map(|op| op.operator.as_str()).collect();
    assert_eq!(
        operators,
        ["CONST", "CONST", "CONST", "CONST", "CONST", "MATMUL", "RESCALE", "ARGMAX"]
    );
    match &graph.ops[0].constant {
        Some(TensorConstant::Inline { values }) => {
            assert_eq!(values, &[12, -3, 7, -5, 20, 1, 8, 2, -14, 0, -9, 11]);
        }
        other => panic!("the weights are written inline: {other:?}"),
    }
    let matmul = &graph.ops[5];
    assert_eq!(
        matmul.argument("B_zp"),
        Some(&TensorArgumentValue::Value("zero_i8".into()))
    );
    let rescale = &graph.ops[6];
    assert_eq!(
        rescale.argument("scale32"),
        Some(&TensorArgumentValue::Bool(true))
    );
    assert_eq!(
        rescale.argument("rounding_mode"),
        Some(&TensorArgumentValue::RoundingMode("SINGLE_ROUND".into()))
    );
    assert_eq!(
        graph.ops[7].argument("axis"),
        Some(&TensorArgumentValue::Integer(2))
    );
    let example_dir = kind_example()
        .parent()
        .expect("the example has a directory")
        .to_path_buf();
    tensor_graph::check(&parsed, &example_dir, "tensor-graph.scxml")
        .unwrap_or_else(|e| panic!("every operator of the example holds: {e:?}"));
}

// ── The extensions it requires (D2) ──────────────────────────────────────────

#[test]
fn the_extensions_a_graph_requires_are_read_from_its_types_and_rounding_modes() {
    let plain = parsed(&graph(CLAMP_Y));
    assert!(model(&plain).extensions.is_empty());
    checked(&graph(CLAMP_Y)).expect("an i8_t CLAMP holds");

    let ports = [
        port("x", "in", "i16_t", "[1, 4]"),
        port("y", "out", "i16_t", "[1, 4]"),
    ]
    .join("\n");
    let wide = graph_of(
        "PRO-INT",
        &ports,
        r#"  <sce:op operator="CLAMP" output="y" dtype="i16_t" shape="[1, 4]" input="x" min_val="-1000" max_val="1000"/>"#,
    );
    assert_eq!(model(&parsed(&wide)).extensions, ["EXT-INT16"]);
    checked(&wide).expect("an i16_t CLAMP holds");

    let rounded = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/forge/resources/tensor_graph_ast_export_min.scxml"),
    )
    .expect("the export fixture reads");
    assert_eq!(model(&parsed(&rounded)).extensions, ["EXT-DOUBLEROUND"]);
    checked(&rounded).expect("every operator of the export fixture holds");
}

// ── What one document decides (D2, D4, D5) ────────────────────────────────────

#[test]
fn a_floating_point_profile_or_type_is_refused_by_its_profile() {
    let error = refused(&graph_of(
        "PRO-FP",
        &port("y", "out", "i8_t", "[1]"),
        CLAMP_Y,
    ))
    .error;
    assert_eq!(
        code_of(&error),
        DiagnosticCode::TensorGraphProfileNotAdmitted
    );

    let ports = [
        port("x", "in", "fp32_t", "[1, 4]"),
        port("y", "out", "i8_t", "[1, 4]"),
    ]
    .join("\n");
    let error = refused(&graph_of("PRO-INT", &ports, CLAMP_Y)).error;
    assert_eq!(
        code_of(&error),
        DiagnosticCode::TensorGraphProfileNotAdmitted
    );
    match validation(error) {
        ValidationError::TensorGraphProfileNotAdmitted { element, written } => {
            assert_eq!(element, "<data id=\"x\">");
            assert_eq!(written, "fp32_t");
        }
        other => panic!("{other:?}"),
    }

    match validation(refused(&graph_of("PRO-MI", "", CLAMP_Y)).error) {
        ValidationError::InvalidAttribute { attr, allowed, .. } => {
            assert_eq!(attr, "sce:tosa-profile");
            assert_eq!(allowed, ["PRO-INT"]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_type_an_operator_or_a_rounding_mode_of_an_experimental_extension_is_refused_by_it() {
    let ports = [
        port("x", "in", "i64_t", "[1, 4]"),
        port("y", "out", "i8_t", "[1, 4]"),
    ]
    .join("\n");
    let extension_of = |text: &str| match validation(refused(text).error) {
        ValidationError::TensorGraphExtensionNotAdmitted { extension, .. } => extension,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        extension_of(&graph_of("PRO-INT", &ports, CLAMP_Y)),
        "EXT-INT64"
    );
    assert_eq!(
        extension_of(&graph(
            r#"  <sce:op operator="MATMUL_T" output="y" dtype="i8_t" shape="[1, 4]"/>"#
        )),
        "EXT-MATMUL-T"
    );
    let rescale = graph(
        r#"  <sce:op operator="CONST" output="m" dtype="i32_t" shape="[1]">1073741824</sce:op>
  <sce:op operator="CONST" output="s" dtype="i8_t" shape="[1]">30</sce:op>
  <sce:op operator="CONST" output="zp" dtype="i8_t" shape="[1]">0</sce:op>
  <sce:op operator="RESCALE" output="y" dtype="i8_t" shape="[1, 4]" input="x" multiplier="m" shift="s" input_zp="zp" output_zp="zp" scale32="true" rounding_mode="INEXACT_ROUND" per_channel="false" input_unsigned="false" output_unsigned="false"/>"#,
    );
    assert_eq!(extension_of(&rescale), "EXT-INEXACTROUND");
    assert_eq!(
        code_of(&refused(&rescale).error),
        DiagnosticCode::TensorGraphExtensionNotAdmitted
    );
}

#[test]
fn an_operator_outside_the_accepted_set_is_refused_with_the_set() {
    let error = refused(&graph(
        r#"  <sce:op operator="CONV2D" output="y" dtype="i8_t" shape="[1, 4]"/>"#,
    ))
    .error;
    assert_eq!(
        code_of(&error),
        DiagnosticCode::TensorGraphOperatorNotAdmitted
    );
    match validation(error) {
        ValidationError::TensorGraphOperatorNotAdmitted {
            operator, admitted, ..
        } => {
            assert_eq!(operator, "CONV2D");
            assert_eq!(
                admitted,
                ["CONST", "IDENTITY", "RESHAPE", "ADD", "CLAMP", "MATMUL", "RESCALE", "ARGMAX"]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_value_defined_twice_is_refused() {
    let error = refused(&graph(&format!(
        "{CLAMP_Y}\n{}",
        r#"  <sce:op operator="IDENTITY" output="x" dtype="i8_t" shape="[1, 4]" input1="y"/>"#
    )))
    .error;
    assert_eq!(code_of(&error), DiagnosticCode::TensorGraphValueRedefined);
    match validation(error) {
        ValidationError::TensorGraphValueRedefined { value, .. } => assert_eq!(value, "x"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_value_read_above_its_definition_or_an_output_no_operator_defines_is_refused() {
    let error = refused(&graph(
        r#"  <sce:op operator="IDENTITY" output="y" dtype="i8_t" shape="[1, 4]" input1="later"/>
  <sce:op operator="IDENTITY" output="later" dtype="i8_t" shape="[1, 4]" input1="x"/>"#,
    ))
    .error;
    assert_eq!(code_of(&error), DiagnosticCode::TensorGraphGraphNotAcyclic);
    match validation(error) {
        ValidationError::TensorGraphNotAcyclic { value, .. } => assert_eq!(value, "later"),
        other => panic!("{other:?}"),
    }

    let error = refused(&graph(
        r#"  <sce:op operator="IDENTITY" output="z" dtype="i8_t" shape="[1, 4]" input1="x"/>"#,
    ))
    .error;
    match validation(error) {
        ValidationError::TensorGraphNotAcyclic { element, value } => {
            assert_eq!(element, "<data id=\"y\">");
            assert_eq!(value, "y");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_zero_point_that_no_const_defines_is_refused() {
    let ports = [
        port("a", "in", "i8_t", "[1, 1, 4]"),
        port("b", "in", "i8_t", "[1, 4, 2]"),
        port("y", "out", "i32_t", "[1, 1, 2]"),
    ]
    .join("\n");
    let error = refused(&graph_of(
        "PRO-INT",
        &ports,
        r#"  <sce:op operator="CONST" output="zp" dtype="i8_t" shape="[1]">0</sce:op>
  <sce:op operator="MATMUL" output="y" dtype="i32_t" shape="[1, 1, 2]" A="a" B="b" A_zp="a" B_zp="zp"/>"#,
    ))
    .error;
    assert_eq!(
        code_of(&error),
        DiagnosticCode::TensorGraphArgumentNotConstant
    );
    match validation(error) {
        ValidationError::TensorGraphArgumentNotConstant {
            argument, value, ..
        } => {
            assert_eq!(argument, "A_zp");
            assert_eq!(value, "a");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_argument_its_operator_does_not_take_is_refused_by_name() {
    match validation(
        refused(&graph(
            r#"  <sce:op operator="CLAMP" output="y" dtype="i8_t" shape="[1, 4]" input="x" min_val="-10" max_val="10" axis="1"/>"#,
        ))
        .error,
    ) {
        ValidationError::AttributeRuleViolated { attr, rule, .. } => {
            assert_eq!(attr, "axis");
            assert!(rule.contains("input, min_val, max_val"), "{rule}");
        }
        other => panic!("{other:?}"),
    }
}

// ── Each operator held to its check (D5) ────────────────────────────────────

#[test]
fn an_operator_whose_types_or_shapes_tosa_refuses_is_refused_by_the_condition() {
    let ports = [
        port("x", "in", "i32_t", "[1, 4]"),
        port("y", "out", "i32_t", "[1, 4]"),
    ]
    .join("\n");
    let text = graph_of(
        "PRO-INT",
        &ports,
        r#"  <sce:op operator="CONST" output="bias" dtype="i32_t" shape="[1, 3]">1 2 3</sce:op>
  <sce:op operator="ADD" output="y" dtype="i32_t" shape="[1, 4]" input1="x" input2="bias"/>"#,
    );
    let refusal = checked(&text).expect_err("ADD of [1, 4] and [1, 3] is refused");
    assert_eq!(
        code_of(&refusal.error),
        DiagnosticCode::TensorGraphShapeMismatch
    );
    assert_eq!(
        refusal.location.line,
        row_of(&text, "operator=\"ADD\""),
        "the refusal is placed at the operator"
    );
    match validation(refusal.error) {
        ValidationError::TensorGraphShapeMismatch { element, condition } => {
            assert_eq!(element, "<sce:op output=\"y\">");
            assert!(condition.starts_with("ADD: "), "{condition}");
        }
        other => panic!("{other:?}"),
    }

    let short = graph(&format!(
        "{}\n{CLAMP_Y}",
        r#"  <sce:op operator="CONST" output="c" dtype="i8_t" shape="[2]">1 2 3</sce:op>"#
    ));
    match validation(checked(&short).expect_err("three values of [2]").error) {
        ValidationError::TensorGraphShapeMismatch { condition, .. } => {
            assert!(condition.starts_with("CONST: "), "{condition}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_graph_output_of_another_type_than_its_value_is_refused() {
    let ports = [
        port("x", "in", "i8_t", "[1, 4]"),
        port("y", "out", "i32_t", "[1, 4]"),
    ]
    .join("\n");
    let error = refused(&graph_of("PRO-INT", &ports, CLAMP_Y)).error;
    assert_eq!(code_of(&error), DiagnosticCode::TensorGraphShapeMismatch);
}

// ── Each REQUIRE held over the domain (D2, D7) ─────────────────────────────

#[test]
fn a_require_an_input_of_the_domain_fails_is_refused_with_that_input() {
    let ports = [
        port("x", "in", "i32_t", "[1, 4]"),
        port("y", "out", "i32_t", "[1, 4]"),
    ]
    .join("\n");
    let text = graph_of(
        "PRO-INT",
        &ports,
        r#"  <sce:op operator="CONST" output="bias" dtype="i32_t" shape="[1, 4]">1 1 1 1</sce:op>
  <sce:op operator="ADD" output="y" dtype="i32_t" shape="[1, 4]" input1="x" input2="bias"/>"#,
    );
    let refusal = checked(&text).expect_err("x + 1 leaves i32_t where x is its most value");
    assert_eq!(
        code_of(&refusal.error),
        DiagnosticCode::TensorGraphUnpredictableReachable
    );
    assert_eq!(
        refusal.location.line,
        row_of(&text, "operator=\"ADD\""),
        "the refusal is placed at the operator"
    );
    match validation(refusal.error) {
        ValidationError::TensorGraphUnpredictableReachable {
            element,
            condition,
            witness,
        } => {
            assert_eq!(element, "<sce:op output=\"y\">");
            assert_eq!(
                condition,
                "ADD: REQUIRE: apply_add_s: a + b is a value of in_t"
            );
            assert_eq!(witness.as_deref(), Some("x at 2147483647 in every element"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_require_the_bounds_do_not_show_is_refused_when_no_extreme_input_fails_it() {
    // The two products cancel on every input whose elements are alike, so no
    // extreme input fails the scale; a = [127, -128] does, and the bounds,
    // [-255, 255] for a value a shift of 8 holds to [-128, 128), name it.
    let ports = [
        port("a", "in", "i8_t", "[1, 1, 2]"),
        port("y", "out", "i8_t", "[1, 1, 1]"),
    ]
    .join("\n");
    let text = graph_of(
        "PRO-INT",
        &ports,
        r#"  <sce:op operator="CONST" output="w" dtype="i8_t" shape="[1, 2, 1]">1 -1</sce:op>
  <sce:op operator="CONST" output="zp8" dtype="i8_t" shape="[1]">0</sce:op>
  <sce:op operator="CONST" output="zp32" dtype="i32_t" shape="[1]">0</sce:op>
  <sce:op operator="CONST" output="m" dtype="i32_t" shape="[1]">1073741824</sce:op>
  <sce:op operator="CONST" output="s" dtype="i8_t" shape="[1]">8</sce:op>
  <sce:op operator="MATMUL" output="scores" dtype="i32_t" shape="[1, 1, 1]" A="a" B="w" A_zp="zp8" B_zp="zp8"/>
  <sce:op operator="RESCALE" output="y" dtype="i8_t" shape="[1, 1, 1]" input="scores" multiplier="m" shift="s" input_zp="zp32" output_zp="zp8" scale32="true" rounding_mode="SINGLE_ROUND" per_channel="false" input_unsigned="false" output_unsigned="false"/>"#,
    );
    let refusal = checked(&text).expect_err("the scale's value is not shown to be in range");
    assert_eq!(refusal.location.line, row_of(&text, "operator=\"RESCALE\""));
    match validation(refusal.error) {
        ValidationError::TensorGraphUnpredictableReachable {
            condition, witness, ..
        } => {
            assert_eq!(
                condition,
                "RESCALE: REQUIRE: apply_scale_32: value >= (-1 << (shift - 1)) && value < (1 << \
                 (shift - 1))"
            );
            assert_eq!(witness, None);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_graph_whose_every_require_holds_on_its_domain_is_admitted() {
    // A byte widened to i32_t before its bias is added: every sum is a value
    // of i32_t, and the scale back to eight bits takes every one of them.
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/forge/resources/tensor_graph_ast_export_min.scxml"),
    )
    .expect("the export fixture reads");
    checked(&text).expect("every REQUIRE of the export fixture holds on its domain");
    let ports = [
        port("x", "in", "i8_t", "[1, 1, 4]"),
        port("y", "out", "i32_t", "[1, 1, 3]"),
    ]
    .join("\n");
    checked(&graph_of(
        "PRO-INT",
        &ports,
        r#"  <sce:op operator="CONST" output="w" dtype="i8_t" shape="[1, 4, 3]">12 -3 7 -5 20 1 8 2 -14 0 -9 11</sce:op>
  <sce:op operator="CONST" output="zp" dtype="i8_t" shape="[1]">-128</sce:op>
  <sce:op operator="MATMUL" output="y" dtype="i32_t" shape="[1, 1, 3]" A="x" B="w" A_zp="zp" B_zp="zp"/>"#,
    ))
    .expect("four products of bytes less a zero point are a value of i32_t");
}

// ── The domain an input's requires narrows (D7) ─────────────────────────

/// `x + 1` of `i32_t` over `[1, 2]`, `x` the input `input`.
fn bias_of_one(input: &str) -> String {
    let ports = [input.to_string(), port("y", "out", "i32_t", "[1, 2]")].join("\n");
    graph_of(
        "PRO-INT",
        &ports,
        r#"  <sce:op operator="CONST" output="bias" dtype="i32_t" shape="[1, 2]">1 1</sce:op>
  <sce:op operator="ADD" output="y" dtype="i32_t" shape="[1, 2]" input1="x" input2="bias"/>"#,
    )
}

#[test]
fn a_domain_its_requires_narrows_admits_a_sum_every_value_of_the_type_would_not() {
    let text = bias_of_one(&input_requiring(
        "x",
        "i32_t",
        "[1, 2]",
        r#"least="-1000" most="1000""#,
    ));
    assert_eq!(
        model(&parsed(&text)).inputs[0].requires,
        Some(TensorDomain {
            least: vec![-1000],
            most: vec![1000],
        })
    );
    checked(&text).expect("x + 1 is a value of i32_t for every x of [-1000, 1000]");
    let whole = bias_of_one(&port("x", "in", "i32_t", "[1, 2]"));
    assert_eq!(model(&parsed(&whole)).inputs[0].requires, None);
    assert_eq!(
        code_of(
            &checked(&whole)
                .expect_err("x + 1 leaves i32_t at its most value")
                .error
        ),
        DiagnosticCode::TensorGraphUnpredictableReachable
    );
}

#[test]
fn a_bound_requires_does_not_write_is_its_data_types_own() {
    let text = graph_of(
        "PRO-INT",
        &[
            input_requiring("x", "i8_t", "[1, 4]", r#"most="5""#),
            port("y", "out", "i8_t", "[1, 4]"),
        ]
        .join("\n"),
        CLAMP_Y,
    );
    assert_eq!(
        model(&parsed(&text)).inputs[0].requires,
        Some(TensorDomain {
            least: vec![-128],
            most: vec![5],
        })
    );
    checked(&text).expect("a CLAMP holds on every domain");
}

#[test]
fn a_witness_is_drawn_from_the_domain_element_by_element() {
    // The first element's most is 2147483646, so x + 1 holds there; the
    // second's is 2147483647, where it leaves i32_t. No element of the
    // domain is -1, so that extreme is not tried.
    let text = bias_of_one(&input_requiring(
        "x",
        "i32_t",
        "[1, 2]",
        r#"least="0 0" most="2147483646 2147483647""#,
    ));
    assert_eq!(
        model(&parsed(&text)).inputs[0].requires,
        Some(TensorDomain {
            least: vec![0, 0],
            most: vec![2147483646, 2147483647],
        })
    );
    let refusal = checked(&text).expect_err("the second element at its most leaves i32_t");
    match validation(refusal.error) {
        ValidationError::TensorGraphUnpredictableReachable {
            condition, witness, ..
        } => {
            assert_eq!(
                condition,
                "ADD: REQUIRE: apply_add_s: a + b is a value of in_t"
            );
            assert_eq!(
                witness.as_deref(),
                Some("x at the most of its domain in every element")
            );
        }
        other => panic!("{other:?}"),
    }
}

/// The attribute and the rule of the refusal of `text` where it is read.
fn rule_refused(text: &str) -> (String, String) {
    match validation(refused(text).error) {
        ValidationError::AttributeRuleViolated { attr, rule, .. } => (attr, rule),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_requires_that_is_no_domain_of_its_input_is_refused_by_its_rule() {
    let with = |input: String| {
        graph_of(
            "PRO-INT",
            &[input, port("y", "out", "i8_t", "[1, 4]")].join("\n"),
            CLAMP_Y,
        )
    };
    let requiring = |requires: &str| with(input_requiring("x", "i8_t", "[1, 4]", requires));

    let (attr, rule) = rule_refused(&requiring(r#"least="1 2 3""#));
    assert_eq!(attr, "least");
    assert!(rule.contains("one per element"), "{rule}");
    let (attr, _) = rule_refused(&requiring(r#"most="128""#));
    assert_eq!(attr, "most", "128 is no value of i8_t");
    let (attr, _) = rule_refused(&requiring(r#"least="ten""#));
    assert_eq!(attr, "least");
    let (attr, rule) = rule_refused(&requiring(r#"least="0 0 6 0" most="5""#));
    assert_eq!(attr, "least", "the third element's least is above its most");
    assert!(rule.contains("no more than most"), "{rule}");
    let (attr, _) = rule_refused(&requiring(r#"least="0" step="2""#));
    assert_eq!(attr, "step");
    let (attr, rule) = rule_refused(&requiring(""));
    assert_eq!(attr, "<sce:requires>");
    assert!(rule.contains("narrows nothing"), "{rule}");

    let twice = with(
        r#"    <data id="x" sce:direction="in" sce:type="tensor" sce:dtype="i8_t" sce:shape="[1, 4]">
      <sce:requires least="0"/>
      <sce:requires most="5"/>
    </data>"#
            .to_string(),
    );
    let (attr, _) = rule_refused(&twice);
    assert_eq!(attr, "<sce:requires> count 2");

    let on_output = graph_of(
        "PRO-INT",
        &[
            port("x", "in", "i8_t", "[1, 4]"),
            r#"    <data id="y" sce:direction="out" sce:type="tensor" sce:dtype="i8_t" sce:shape="[1, 4]">
      <sce:requires least="0"/>
    </data>"#
                .to_string(),
        ]
        .join("\n"),
        CLAMP_Y,
    );
    let (attr, rule) = rule_refused(&on_output);
    assert_eq!(attr, "<sce:requires>");
    assert!(rule.contains("only an input has a domain"), "{rule}");
}

// ── The obligations each operator carries (D2) ──────────────────────────────

#[test]
fn each_operator_carries_its_well_formedness_and_each_that_states_a_require_its_totality() {
    let text = std::fs::read_to_string(kind_example()).expect("the example reads");
    let listed: Vec<(String, &str, &str)> = tensor_graph::obligations(model(&parsed(&text)))
        .into_iter()
        .map(|o| (o.output, o.operator, o.kind.name()))
        .collect();
    let expected = [
        ("weights", "CONST", "well-formed"),
        ("zero_i8", "CONST", "well-formed"),
        ("zero_i32", "CONST", "well-formed"),
        ("multiplier", "CONST", "well-formed"),
        ("shift", "CONST", "well-formed"),
        ("scores", "MATMUL", "well-formed"),
        ("scores", "MATMUL", "total"),
        ("logits", "RESCALE", "well-formed"),
        ("logits", "RESCALE", "total"),
        ("gesture", "ARGMAX", "well-formed"),
        ("gesture", "ARGMAX", "total"),
    ]
    .map(|(output, operator, kind)| (output.to_string(), operator, kind));
    assert_eq!(listed, expected);
    let total = tensor_graph::ObligationKind::Total;
    assert_eq!(total.discharger(), "interval-analysis");
    assert_eq!(
        tensor_graph::ObligationKind::WellFormed.discharger(),
        "operator-check"
    );
}

// ── A constant's file (D5) ────────────────────────────────────────────────

/// [`graph`] with a CONST of the four bytes of `four_bytes.i8` declared with
/// `sha256`, read from `src`.
fn file_constant(src: &str, sha256: &str) -> String {
    graph(&format!(
        r#"  <sce:op operator="CONST" output="c" dtype="i8_t" shape="[4]" src="{src}" sha256="{sha256}"/>
{CLAMP_Y}"#
    ))
}

#[test]
fn a_constant_file_is_read_and_held_to_its_digest() {
    let text = file_constant("four_bytes.i8", FOUR_BYTES_SHA256);
    match &model(&parsed(&text)).ops[0].constant {
        Some(TensorConstant::File { src, sha256 }) => {
            assert_eq!(src, "four_bytes.i8");
            assert_eq!(sha256, FOUR_BYTES_SHA256);
        }
        other => panic!("{other:?}"),
    }
    checked(&text).expect("the file holds its digest and four i8_t values");

    let declared = "0".repeat(64);
    let refusal = checked(&file_constant("four_bytes.i8", &declared))
        .expect_err("the digest is not the file's");
    assert_eq!(
        code_of(&refusal.error),
        DiagnosticCode::TensorGraphConstantDigestMismatch
    );
    match validation(refusal.error) {
        ValidationError::TensorGraphConstantDigestMismatch {
            path,
            declared: written,
            computed,
            ..
        } => {
            assert_eq!(path, "four_bytes.i8");
            assert_eq!(written, declared);
            assert_eq!(computed, FOUR_BYTES_SHA256);
        }
        other => panic!("{other:?}"),
    }

    let refusal =
        checked(&file_constant("absent.i8", FOUR_BYTES_SHA256)).expect_err("no such file");
    assert!(
        matches!(refusal.error, ForgeError::Io { .. }),
        "{:?}",
        refusal.error
    );
}

#[test]
fn a_constant_is_written_or_named_never_both() {
    let text = graph(&format!(
        r#"  <sce:op operator="CONST" output="c" dtype="i8_t" shape="[4]" src="four_bytes.i8" sha256="{FOUR_BYTES_SHA256}">1 2 3 4</sce:op>
{CLAMP_Y}"#
    ));
    match validation(refused(&text).error) {
        ValidationError::AttributeRuleViolated { attr, .. } => assert_eq!(attr, "src"),
        other => panic!("{other:?}"),
    }
}

// ── Every backend refuses it by name (D9) ──────────────────────────────────

#[test]
fn every_backend_refuses_a_tensor_graph_by_name() {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    for language in Language::ALL.iter().copied() {
        assert_eq!(
            codegen_matrix::lookup(ForgeKind::TensorGraph, language),
            EmitOutcome::RuntimeMissing,
            "{language:?}"
        );
        let refusal = match sce_build::compile_forge_file(
            &fixture_dir().join("clamp_graph.scxml"),
            language,
            &[],
            &options,
        ) {
            Ok(_) => panic!("{language:?} generated a tensor graph"),
            Err(refusal) => refusal,
        };
        assert_eq!(
            code_of(&refusal.error),
            DiagnosticCode::GenerateUnsupportedFeature,
            "{language:?}"
        );
        match refusal.error {
            ForgeError::Generate(boxed) => match *boxed {
                GenerateError::UnsupportedFeature { detail, .. } => {
                    assert!(detail.starts_with("tensor-graph 'clamp_graph'"), "{detail}");
                    assert!(detail.contains(tensor_graph::NOT_GENERATED), "{detail}");
                }
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }
}
