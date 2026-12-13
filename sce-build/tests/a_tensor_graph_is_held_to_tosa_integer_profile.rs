// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The `tensor-graph` kind (docs/adr/0177, D2 to D5 and D9): a document read
//! as its profile, its ports and its operators, the extensions it requires
//! read from its types and rounding modes, every refusal of what one document
//! decides by its code, each operator held to its check in the reference
//! evaluator, each operator's REQUIREs held over the graph's domain, a
//! constant's file held to its digest, the Rust lane's function, the numerical
//! harness's oracle held to the reference evaluator, and every other backend's
//! refusal to generate one by name.
//!
//! What a document states alone is judged on inline documents; a constant
//! read from a file is judged on the files under
//! `sce-build/tests/fixtures/tensor_graph/`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::{self, EmitOutcome};
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located, ValidationError};
use sce_build::forge::model::{
    ForgeDocument, ForgeKind, ParsedForge, RuntimeDep, TensorArgumentValue, TensorConstant,
    TensorDomain, TensorGraphModel,
};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::tensor_graph::{self, lowering, Evaluation};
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

/// The directory of the numerical harness's documents.
fn resource_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The graph of every operator the numerical harness holds to its oracle.
const MLP: &str = "tensor_graph_mlp";
const ELEMENTWISE: &str = "tensor_graph_elementwise";
const REDUCE_CAST: &str = "tensor_graph_reduce_cast";
const TABLE: &str = "tensor_graph_table";
const LAYOUT: &str = "tensor_graph_layout";
const SHAPE: &str = "tensor_graph_shape";
const GATHER: &str = "tensor_graph_gather";
const POOL: &str = "tensor_graph_pool";
const CONV: &str = "tensor_graph_conv";
const RESIZE: &str = "tensor_graph_resize";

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
    // A graph whose domain is narrower than the types that hold its inputs
    // reports an input outside it through the runtime's error.
    assert_eq!(
        ForgeKind::TensorGraph.max_runtime_dep(),
        RuntimeDep::ForgeRuntime
    );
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
        r#"  <sce:op operator="FFT2D" output="y" dtype="i8_t" shape="[1, 4]"/>"#,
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
            assert_eq!(operator, "FFT2D");
            assert_eq!(
                admitted,
                [
                    "CONST",
                    "IDENTITY",
                    "RESHAPE",
                    "ADD",
                    "CLAMP",
                    "MATMUL",
                    "RESCALE",
                    "ARGMAX",
                    "ARITHMETIC_RIGHT_SHIFT",
                    "BITWISE_AND",
                    "BITWISE_OR",
                    "BITWISE_XOR",
                    "INTDIV",
                    "LOGICAL_AND",
                    "LOGICAL_LEFT_SHIFT",
                    "LOGICAL_RIGHT_SHIFT",
                    "LOGICAL_OR",
                    "LOGICAL_XOR",
                    "MAXIMUM",
                    "MINIMUM",
                    "MUL",
                    "SUB",
                    "ABS",
                    "BITWISE_NOT",
                    "CLZ",
                    "LOGICAL_NOT",
                    "NEGATE",
                    "SELECT",
                    "EQUAL",
                    "GREATER",
                    "GREATER_EQUAL",
                    "REDUCE_ALL",
                    "REDUCE_ANY",
                    "REDUCE_MAX",
                    "REDUCE_MIN",
                    "REDUCE_SUM",
                    "CAST",
                    "TABLE",
                    "REVERSE",
                    "TRANSPOSE",
                    "CONST_SHAPE",
                    "CONCAT",
                    "PAD",
                    "SLICE",
                    "TILE",
                    "GATHER",
                    "SCATTER",
                    "AVG_POOL2D",
                    "MAX_POOL2D",
                    "CONV2D",
                    "CONV3D",
                    "DEPTHWISE_CONV2D",
                    "TRANSPOSE_CONV2D",
                    "RESIZE",
                ]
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

/// TRANSPOSE's `perms` is written as a list of `i32_t`, read as one and
/// shown as one on the document's page; a list of another form is refused by
/// its rule, and a list that is no permutation of the input's dimensions by
/// the check's condition.
#[test]
fn a_permutation_is_written_as_a_list_of_i32() {
    let transposed = |perms: &str| {
        graph_of(
            "PRO-INT",
            &[
                port("x", "in", "i8_t", "[2, 3]"),
                port("y", "out", "i8_t", "[3, 2]"),
            ]
            .join("\n"),
            &format!(
                r#"  <sce:op operator="TRANSPOSE" output="y" dtype="i8_t" shape="[3, 2]" input1="x" perms="{perms}"/>"#
            ),
        )
    };
    let read = parsed(&transposed("[1, 0]"));
    assert_eq!(
        model(&read).ops[0].argument("perms"),
        Some(&TensorArgumentValue::Integers(vec![1, 0]))
    );
    let page = sce_build::forge::pseudo::render(&read.document).expect("a tensor graph renders");
    assert!(page.contains("perms: [1, 0]"), "{page}");
    for written in ["1 0", "[1, ten]", "[2147483648, 0]"] {
        let (attr, rule) = rule_refused(&transposed(written));
        assert_eq!(attr, "perms", "{written}");
        assert!(rule.contains("a list of integers of i32_t"), "{rule}");
    }
    match validation(
        checked(&transposed("[0, 0]"))
            .expect_err("a dimension named twice")
            .error,
    ) {
        ValidationError::TensorGraphShapeMismatch { condition, .. } => {
            assert!(condition.starts_with("TRANSPOSE: "), "{condition}");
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
    assert_eq!(total.dischargers(), &["interval-analysis"]);
    assert_eq!(
        tensor_graph::ObligationKind::WellFormed.dischargers(),
        &["operator-check"]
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

// ── Every backend lowers it (D9) ──

/// The unit the lane of `language` writes for the graph at `path`.
fn unit_in(path: &Path, language: Language) -> String {
    let output =
        sce_build::compile_forge_file(path, language, &[], &ForgeCompileOptions::default())
            .unwrap_or_else(|e| panic!("the {language:?} lane lowers {}: {e}", path.display()));
    assert_eq!(output.files.len(), 1, "{:?}", output.files);
    output
        .files
        .into_iter()
        .map(|(_, code)| code)
        .next()
        .expect("one unit")
}

/// The unit the Rust lane writes for the graph at `path`.
fn rust_unit(path: &Path) -> String {
    unit_in(path, Language::Rust)
}

/// Every backend lowers a tensor graph (D9): each is a lane of
/// `codegen_matrix::TENSOR_GRAPH_BACKENDS`, which the matrix answers with the
/// lane's template, and each generates the graph.
#[test]
fn every_backend_lowers_a_tensor_graph() {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    let lowering: BTreeSet<&str> = codegen_matrix::TENSOR_GRAPH_BACKENDS
        .iter()
        .map(|language| language.canonical_name())
        .collect();
    let every: BTreeSet<&str> = Language::ALL
        .iter()
        .map(|language| language.canonical_name())
        .collect();
    assert_eq!(lowering, every, "every backend lowers a tensor graph");
    for language in Language::ALL.iter().copied() {
        assert_eq!(
            codegen_matrix::lookup(ForgeKind::TensorGraph, language),
            EmitOutcome::Emit,
            "{language:?}"
        );
        if let Err(refusal) = sce_build::compile_forge_file(
            &fixture_dir().join("clamp_graph.scxml"),
            language,
            &[],
            &options,
        ) {
            panic!("{language:?} refused a tensor graph: {refusal}");
        }
    }
}

/// A read moved back before its input's first element (a `base` below 0:
/// PAD's, CONCAT's and a pool's or a convolution's padding) is printed by
/// every lane as the sum of its terms less the distance: each lane writes
/// every graph that has one, and Rust reads the input PAD pads at the sum
/// less 3. Red if a template negates the read and not its base, which is a
/// render error.
#[test]
fn a_read_before_its_inputs_first_element_is_printed_by_every_lane() {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    for graph in [SHAPE, POOL, CONV] {
        let path = resource_dir().join(format!("{graph}.scxml"));
        for language in Language::ALL.iter().copied() {
            if let Err(refusal) = sce_build::compile_forge_file(&path, language, &[], &options) {
                panic!("{language:?} does not write {graph}: {refusal}");
            }
        }
    }
    let unit = rust_unit(&resource_dir().join(format!("{SHAPE}.scxml")));
    assert!(unit.contains(" - 3]"), "{unit}");
}

/// What a template looks up by an element type, its mask and its half among
/// them, is the value it finds, never the table it looks in: every lane
/// writes every graph of the numerical harness with no table of types, and no
/// lookup of one by `held`, left in its text. Red if a macro writes such a
/// table outside `{{ }}`, as each lane's `wrap` did, which no compiler of
/// the lane reads.
#[test]
fn no_lane_writes_a_table_of_types_into_a_graph() {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    let leaked = [
        r#"{"bool":"#,
        r#"{"i8":"#,
        r#"{"i16":"#,
        r#"{"i32":"#,
        r#"{"i64":"#,
        "}[held]",
        "}[s.held]",
    ];
    for graph in [
        MLP,
        ELEMENTWISE,
        REDUCE_CAST,
        TABLE,
        LAYOUT,
        SHAPE,
        GATHER,
        POOL,
        CONV,
        RESIZE,
    ] {
        let path = resource_dir().join(format!("{graph}.scxml"));
        for language in codegen_matrix::TENSOR_GRAPH_BACKENDS.iter().copied() {
            let output = sce_build::compile_forge_file(&path, language, &[], &options)
                .unwrap_or_else(|e| panic!("{language:?} does not write {graph}: {e}"));
            for (name, code) in &output.files {
                for text in leaked {
                    assert!(
                        !code.contains(text),
                        "{language:?} writes `{text}` into {graph} ({name:?}):\n{code}"
                    );
                }
            }
        }
    }
}

/// Each statement a lane writes for a graph ends its own line. The templates
/// are rendered with `trim_blocks`, which takes the newline after a block tag:
/// a line of code that ends in one loses its newline, and the next statement
/// runs onto it after its indentation, which Go, Kotlin, Python and Swift
/// refuse. So no line a lane writes for a graph of the numerical harness holds
/// two blanks or a tab after its indentation, a comment aside. Red if a lane
/// writes RESIZE's quotient, or CONCAT's pieces, with a block tag at the end
/// of the line.
#[test]
fn each_statement_of_a_graph_ends_its_own_line() {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    let mut runs = Vec::new();
    for graph in [
        MLP,
        ELEMENTWISE,
        REDUCE_CAST,
        TABLE,
        LAYOUT,
        SHAPE,
        GATHER,
        POOL,
        CONV,
        RESIZE,
    ] {
        let path = resource_dir().join(format!("{graph}.scxml"));
        for language in codegen_matrix::TENSOR_GRAPH_BACKENDS.iter().copied() {
            let output = sce_build::compile_forge_file(&path, language, &[], &options)
                .unwrap_or_else(|e| panic!("{language:?} does not write {graph}: {e}"));
            for (name, code) in &output.files {
                for (at, line) in code.lines().enumerate() {
                    if runs_on(line) {
                        runs.push(format!(
                            "{language:?} {graph} ({name:?}) {}: {line}",
                            at + 1
                        ));
                    }
                }
            }
        }
    }
    assert!(
        runs.is_empty(),
        "{} lines run a statement onto the one before:\n{}",
        runs.len(),
        runs.join("\n")
    );
}

/// Whether `line` holds code, two blanks or a tab, and more code: the shape of
/// a statement run onto the one before it. Its indentation, the blanks that end
/// it, a line that is a comment and the blanks before a comment that ends a
/// line, as `}  // namespace` ends a C++ header, are no such run.
fn runs_on(line: &str) -> bool {
    let code = line.trim();
    let opens = |text: &str, openers: &[&str]| openers.iter().any(|o| text.starts_with(o));
    if opens(code, &["//", "/*", "*", "#"]) {
        return false;
    }
    let mut rest = code;
    while let Some(at) = rest.find([' ', '\t']) {
        let blanks = &rest[at..];
        let next = blanks.trim_start();
        let run = blanks.len() - next.len() > 1 || blanks.starts_with('\t');
        if run && !opens(next, &["//", "/*", "#"]) {
            return true;
        }
        rest = next;
    }
    false
}

/// A graph whose inputs take every value of their types is one function of
/// arrays that cannot fail, and needs no runtime.
#[test]
fn the_rust_lane_prints_a_graph_as_one_function_of_arrays() {
    let unit = rust_unit(&fixture_dir().join("clamp_graph.scxml"));
    assert!(unit.contains("pub struct ClampGraphOutputs {"), "{unit}");
    assert!(unit.contains("pub y: [i8; 4],"), "{unit}");
    assert!(
        unit.contains("pub fn clamp_graph(x: &[i8; 4]) -> ClampGraphOutputs {"),
        "{unit}"
    );
    assert!(unit.contains(".clamp(-10, 10)"), "{unit}");
    assert!(!unit.contains("Precondition"), "{unit}");
    assert!(!unit.contains("sce_forge_runtime"), "{unit}");

    let text = std::fs::read_to_string(fixture_dir().join("clamp_graph.scxml")).expect("reads");
    let parsed = parsed(&text);
    assert_eq!(parsed.document.runtime_dep(), RuntimeDep::None);
    assert!(!tensor_graph::checks_its_domain(model(&parsed)));

    // The kind example, of a MATMUL, a RESCALE and an ARGMAX, is lowered too:
    // its CONSTs are statics and its value is the ARGMAX's.
    let unit = rust_unit(&kind_example());
    assert!(unit.contains("pub fn "), "{unit}");
    assert!(unit.contains("static "), "{unit}");
    assert!(unit.contains("// ARGMAX `gesture`"), "{unit}");
}

/// A domain narrower than the type an input is held in is checked at the
/// function's entry, one bound for every element where one is written and a
/// static of the bounds where each element has its own, and an input outside
/// it is reported as the runtime's precondition failure.
#[test]
fn a_domain_narrower_than_its_type_is_checked_at_the_entry() {
    let path = resource_dir().join(format!("{MLP}.scxml"));
    let unit = rust_unit(&path);
    assert!(
        unit.contains(
            "pub fn tensor_graph_mlp(x: &[i8; 4], offset: &[i32; 3]) -> \
             Result<TensorGraphMlpOutputs, ::sce_forge_runtime::algorithm::AlgorithmError> {"
        ),
        "{unit}"
    );
    assert!(
        unit.contains("x.iter().all(|sce_e| (-100..=100).contains(sce_e))"),
        "{unit}"
    );
    assert!(
        unit.contains("static SCE_LEAST_OFFSET: [i32; 3] = [-1000, -2000, 0];"),
        "{unit}"
    );
    assert!(
        unit.contains("static SCE_MOST_OFFSET: [i32; 3] = [1000, 2000, 500];"),
        "{unit}"
    );
    assert!(
        unit.contains("return Err(::sce_forge_runtime::algorithm::AlgorithmError::Precondition);"),
        "{unit}"
    );

    // A graph is named by its file, as `compile_forge_file` names it, so it is
    // read under its own label here and not `LABEL`'s `probe`.
    let text = std::fs::read_to_string(&path).expect("reads");
    let label = DocumentLabel {
        identifier: MLP,
        diagnostic_label: "tensor_graph_mlp.scxml",
    };
    let parsed = parse_forge_with_imports(&text, label)
        .unwrap_or_else(|e| panic!("the graph is read: {e:?}"))
        .expect("a forge document");
    assert_eq!(parsed.document.runtime_dep(), RuntimeDep::ForgeRuntime);
    let graph = model(&parsed);
    assert!(tensor_graph::checks_its_domain(graph));

    let signature = lowering::signature(graph, Language::Rust).expect("every name is apart");
    assert_eq!(signature.function, MLP);
    assert!(signature.fails);
    let ports = |ports: &[lowering::Port]| -> Vec<(String, String, &'static str)> {
        ports
            .iter()
            .map(|p| (p.name.clone(), p.ident.clone(), p.element))
            .collect()
    };
    assert_eq!(
        ports(&signature.inputs),
        [
            ("x".to_string(), "x".to_string(), "i8"),
            ("offset".to_string(), "offset".to_string(), "i32"),
        ]
    );
    assert_eq!(
        ports(&signature.outputs),
        [
            ("cls".to_string(), "cls".to_string(), "i32"),
            ("scores".to_string(), "scores".to_string(), "i8"),
            ("level".to_string(), "level".to_string(), "i8"),
        ]
    );
}

/// The C lane prints the same lowering as one header: a struct of the
/// outputs' arrays, a table of each CONST, and a `static inline` function
/// that fills one array per value and reports an input outside its domain as
/// the forge runtime's precondition failure, in a result beside its outputs.
#[test]
fn the_c_lane_prints_a_graph_as_one_header_of_arrays() {
    let unit = unit_in(&fixture_dir().join("clamp_graph.scxml"), Language::C11);
    assert!(unit.contains("} clamp_graph_outputs_t;"), "{unit}");
    assert!(unit.contains("    int8_t y[4];"), "{unit}");
    assert!(
        unit.contains("static inline clamp_graph_outputs_t clamp_graph(const int8_t x[4]) {"),
        "{unit}"
    );
    assert!(
        unit.contains("(sce_value < -10 ? -10 : (sce_value > 10 ? 10 : sce_value))"),
        "{unit}"
    );
    assert!(!unit.contains("sce/c/forge/algorithm.h"), "{unit}");

    // The C forge runtime's integer header, under its own directory
    // (`sce/c/forge`), never the C++ one of the same name.
    let unit = unit_in(&resource_dir().join(format!("{MLP}.scxml")), Language::C11);
    assert!(
        unit.contains("#include \"sce/c/forge/algorithm.h\""),
        "{unit}"
    );
    assert!(!unit.contains("\"sce/forge/algorithm.h\""), "{unit}");
    assert!(
        unit.contains(
            "static inline tensor_graph_mlp_result_t tensor_graph_mlp(const int8_t x[4], \
             const int32_t offset[3]) {"
        ),
        "{unit}"
    );
    assert!(
        unit.contains("if (x[sce_e] < -100 || x[sce_e] > 100) {"),
        "{unit}"
    );
    assert!(
        unit.contains(
            "static const int32_t TENSOR_GRAPH_MLP_SCE_LEAST_OFFSET[3] = { -1000, -2000, 0 };"
        ),
        "{unit}"
    );
    assert!(
        unit.contains(
            "return (tensor_graph_mlp_result_t){ .ok = false, .why = \
             SCE_FORGE_ALGORITHM_PRECONDITION };"
        ),
        "{unit}"
    );
    // TOSA's arithmetic shift is a floor, which C leaves to the
    // implementation for a negative value.
    assert!(
        unit.contains("sce_scaled < 0 ? ~(~sce_scaled >> "),
        "{unit}"
    );
}

/// The C++ lane prints the same lowering as one header: a struct of the
/// outputs' `std::array`s in the unit's namespace, a constant of each CONST,
/// and a function that reports an input outside its domain as the forge
/// runtime's precondition failure.
#[test]
fn the_cpp_lane_prints_a_graph_as_one_header_of_arrays() {
    let unit = unit_in(&fixture_dir().join("clamp_graph.scxml"), Language::Cpp);
    assert!(
        unit.contains("namespace SCE::Generated::ClampGraph {"),
        "{unit}"
    );
    assert!(unit.contains("struct ClampGraphOutputs {"), "{unit}");
    assert!(
        unit.contains("    std::array<std::int8_t, 4> y{};"),
        "{unit}"
    );
    assert!(
        unit.contains(
            "inline ClampGraphOutputs clamp_graph(const std::array<std::int8_t, 4> &x) {"
        ),
        "{unit}"
    );
    assert!(!unit.contains("sce/forge/algorithm.h"), "{unit}");

    let unit = unit_in(&resource_dir().join(format!("{MLP}.scxml")), Language::Cpp);
    assert!(unit.contains("#include <sce/forge/algorithm.h>"), "{unit}");
    assert!(
        unit.contains(
            "inline SCE::Forge::AlgorithmResult<TensorGraphMlpOutputs> tensor_graph_mlp(\
             const std::array<std::int8_t, 4> &x, const std::array<std::int32_t, 3> &offset) {"
        ),
        "{unit}"
    );
    assert!(
        unit.contains(
            "inline constexpr std::array<std::int32_t, 3> TENSOR_GRAPH_MLP_SCE_MOST_OFFSET{ 1000, \
             2000, 500 };"
        ),
        "{unit}"
    );
    assert!(
        unit.contains(
            "return SCE::Forge::AlgorithmResult<TensorGraphMlpOutputs>::failure(\
             SCE::Forge::AlgorithmError::Precondition);"
        ),
        "{unit}"
    );
    assert!(
        unit.contains("sce_scaled < 0 ? ~(~sce_scaled >> "),
        "{unit}"
    );
}

/// The Go lane prints the same lowering as one file of its package: a struct
/// of the outputs' arrays with exported fields, a package variable of each
/// CONST that no caller can reach, and an exported function of arrays passed
/// by value that returns the forge runtime's precondition failure as its
/// error.
#[test]
fn the_go_lane_prints_a_graph_as_one_function_of_arrays() {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    let generate = |path: &Path| -> String {
        let output = sce_build::compile_forge_file(path, Language::Go, &[], &options)
            .unwrap_or_else(|e| panic!("the Go lane lowers {}: {e}", path.display()));
        output
            .files
            .into_iter()
            .map(|(_, code)| code)
            .next()
            .expect("one unit")
    };
    let unit = generate(&fixture_dir().join("clamp_graph.scxml"));
    assert!(unit.contains("package clamp_graph"), "{unit}");
    assert!(unit.contains("type ClampGraphOutputs struct {"), "{unit}");
    assert!(unit.contains("\tY [4]int8"), "{unit}");
    assert!(
        unit.contains("func ClampGraph(x [4]int8) ClampGraphOutputs {"),
        "{unit}"
    );
    assert!(!unit.contains("scealgorithm"), "{unit}");

    let unit = generate(&resource_dir().join(format!("{MLP}.scxml")));
    assert!(
        unit.contains("scealgorithm \"github.com/newmassrael/sce-forge-runtime/algorithm\""),
        "{unit}"
    );
    assert!(
        unit.contains(
            "func TensorGraphMlp(x [4]int8, offset [3]int32) (TensorGraphMlpOutputs, error) {"
        ),
        "{unit}"
    );
    assert!(
        unit.contains("var sce_SCE_LEAST_OFFSET = [3]int32{-1000, -2000, 0}"),
        "{unit}"
    );
    assert!(
        unit.contains("return TensorGraphMlpOutputs{}, scealgorithm.Precondition"),
        "{unit}"
    );
}

/// The Kotlin lane prints the same lowering as one file of its package: a
/// class of the outputs' primitive arrays, a private constant of each CONST,
/// and a function that checks each array's length, which its type does not
/// state, and returns an input outside its domain as the forge runtime's
/// precondition failure.
#[test]
fn the_kotlin_lane_prints_a_graph_as_one_function_of_arrays() {
    let unit = unit_in(&fixture_dir().join("clamp_graph.scxml"), Language::Kotlin);
    assert!(unit.contains("class ClampGraphOutputs("), "{unit}");
    assert!(unit.contains("    val y: ByteArray,"), "{unit}");
    assert!(
        unit.contains("fun clampGraph(x: ByteArray): ClampGraphOutputs {"),
        "{unit}"
    );
    assert!(
        unit.contains("kotlin.require(x.size == 4) { \"the input x holds 4 elements\" }"),
        "{unit}"
    );
    assert!(
        unit.contains(
            "(if (sce_value < -10L) -10L else if (sce_value > 10L) 10L else sce_value).toByte()"
        ),
        "{unit}"
    );
    assert!(!unit.contains("AlgorithmResult"), "{unit}");

    let unit = unit_in(
        &resource_dir().join(format!("{MLP}.scxml")),
        Language::Kotlin,
    );
    assert!(
        unit.contains(
            "fun tensorGraphMlp(x: ByteArray, offset: IntArray): \
             com.sce.forge.runtime.AlgorithmResult<TensorGraphMlpOutputs> {"
        ),
        "{unit}"
    );
    assert!(
        unit.contains(
            "private val SCE_LEAST_OFFSET: IntArray = kotlin.intArrayOf(-1000, -2000, 0)"
        ),
        "{unit}"
    );
    assert!(
        unit.contains(
            "return com.sce.forge.runtime.AlgorithmResult.Failed(\
             com.sce.forge.runtime.AlgorithmError.Precondition)"
        ),
        "{unit}"
    );
    // The arithmetic shift of a 64-bit value, by a channel's own shift.
    assert!(
        unit.contains(" shr kotlin.intArrayOf(31, 36, 33)[sce_channel])"),
        "{unit}"
    );
}

/// The Python lane prints the same lowering as one module: a frozen dataclass
/// of the outputs' tuples, a tuple of each CONST, and a function of sequences
/// that checks each one's length, which its type does not state, raises the
/// forge runtime's precondition failure for an input outside its domain, and
/// keeps the low bits of a result TOSA truncates, since Python's integers do
/// not.
#[test]
fn the_python_lane_prints_a_graph_as_one_function_of_sequences() {
    let unit = unit_in(&fixture_dir().join("clamp_graph.scxml"), Language::Python);
    assert!(
        unit.contains("@dataclass(frozen=True)\nclass ClampGraphOutputs:"),
        "{unit}"
    );
    assert!(unit.contains("    y: tuple[int, ...]\n"), "{unit}");
    assert!(
        unit.contains("def clamp_graph(x: Sequence[int]) -> ClampGraphOutputs:"),
        "{unit}"
    );
    assert!(
        unit.contains(
            "    if len(x) != 4:\n        raise ValueError(\"the input x holds 4 elements\")"
        ),
        "{unit}"
    );
    assert!(
        unit.contains("y[sce_o] = -10 if sce_value < -10 else 10 if sce_value > 10 else sce_value"),
        "{unit}"
    );
    assert!(unit.contains("        y=(*y,),"), "{unit}");
    assert!(!unit.contains("sce_algorithm"), "{unit}");

    let unit = unit_in(
        &resource_dir().join(format!("{MLP}.scxml")),
        Language::Python,
    );
    assert!(
        unit.contains("from sce_forge_runtime import algorithm as sce_algorithm"),
        "{unit}"
    );
    assert!(
        unit.contains(
            "def tensor_graph_mlp(x: Sequence[int], offset: Sequence[int]) -> \
             TensorGraphMlpOutputs:"
        ),
        "{unit}"
    );
    assert!(
        unit.contains("SCE_LEAST_OFFSET: Final[tuple[int, ...]] = (-1000, -2000, 0)"),
        "{unit}"
    );
    assert!(
        unit.contains("        if x[sce_e] < -100 or x[sce_e] > 100:"),
        "{unit}"
    );
    assert!(
        unit.contains(
            "raise sce_algorithm.AlgorithmFailure(sce_algorithm.AlgorithmError.PRECONDITION)"
        ),
        "{unit}"
    );
    // The arithmetic shift of an exact value, by a channel's own shift.
    assert!(unit.contains(" >> (31, 36, 33)[sce_channel])"), "{unit}");
    // The unsigned level, 255 where its low 32 bits read unsigned are not
    // below it, then the low 8 bits read as an i8_t.
    assert!(
        unit.contains("sce_kept = sce_result if (sce_result & 4294967295) < 255 else 255"),
        "{unit}"
    );
    assert!(
        unit.contains("level[sce_o] = ((sce_kept + 128) & 255) - 128"),
        "{unit}"
    );
}

/// The Swift lane prints the same lowering as one caseless enum of the module:
/// a nested struct of the outputs' arrays, a private static array of each
/// CONST, and a static function of arrays that traps on an array of another
/// length, which its type does not state, throws the forge runtime's
/// precondition failure for an input outside its domain, and keeps the low
/// bits of a result TOSA truncates.
#[test]
fn the_swift_lane_prints_a_graph_as_one_function_of_arrays() {
    let unit = unit_in(&fixture_dir().join("clamp_graph.scxml"), Language::Swift);
    assert!(unit.contains("public enum ClampGraph {"), "{unit}");
    assert!(
        unit.contains("    public struct Outputs: Equatable, Sendable {"),
        "{unit}"
    );
    assert!(unit.contains("        public let y: [Int8]\n"), "{unit}");
    assert!(
        unit.contains("    public static func clampGraph(_ x: [Int8]) -> Outputs {"),
        "{unit}"
    );
    assert!(
        unit.contains("Swift.precondition(x.count == 4, \"the input x holds 4 elements\")"),
        "{unit}"
    );
    assert!(
        unit.contains(
            "let sce_clipped: Int64 = sce_value < -10 ? -10 : (sce_value > 10 ? 10 : sce_value)"
        ),
        "{unit}"
    );
    assert!(
        unit.contains("y[sce_o] = Int8(truncatingIfNeeded: sce_clipped)"),
        "{unit}"
    );
    assert!(!unit.contains("SceForgeRuntime"), "{unit}");
    assert!(!unit.contains("throws"), "{unit}");

    let unit = unit_in(
        &resource_dir().join(format!("{MLP}.scxml")),
        Language::Swift,
    );
    assert!(unit.contains("import SceForgeRuntime"), "{unit}");
    assert!(
        unit.contains(
            "    public static func tensorGraphMlp(_ x: [Int8], _ offset: [Int32]) \
             throws(AlgorithmError) -> Outputs {"
        ),
        "{unit}"
    );
    assert!(
        unit.contains("    private static let SCE_LEAST_OFFSET: [Int32] = [-1000, -2000, 0]"),
        "{unit}"
    );
    assert!(
        unit.contains("            if x[sce_e] < -100 || x[sce_e] > 100 {"),
        "{unit}"
    );
    assert!(
        unit.contains("                throw AlgorithmError.precondition"),
        "{unit}"
    );
    // The arithmetic shift of a 64-bit value, by a channel's own shift.
    assert!(
        unit.contains("(sce_scaled >> ([31, 36, 33] as [Int64])[sce_channel])"),
        "{unit}"
    );
    // The unsigned level, 255 where its low 32 bits read unsigned are not
    // below it, then the low 8 bits read as an i8_t.
    assert!(
        unit.contains("let sce_kept: Int64 = (sce_result & 4294967295) < 255 ? sce_result : 255"),
        "{unit}"
    );
    assert!(
        unit.contains("level[sce_o] = Int8(truncatingIfNeeded: sce_kept)"),
        "{unit}"
    );
    // A step whose arguments do not read its element's offset, ARGMAX's
    // one class, still writes that element: the loop names it.
    assert!(unit.contains("        for sce_o in 0..<1 {\n"), "{unit}");
    assert!(
        unit.contains("cls[sce_o] = Int32(truncatingIfNeeded: sce_at)"),
        "{unit}"
    );
    assert!(!unit.contains("for _ in 0..<"), "{unit}");
}

/// A bound `<sce:requires>` writes that is its type's own narrows nothing, so
/// the function checks nothing.
#[test]
fn a_domain_that_is_the_whole_type_is_not_checked() {
    let whole = graph_of(
        "PRO-INT",
        &[
            input_requiring("x", "i8_t", "[1, 4]", r#"least="-128" most="127""#),
            port("y", "out", "i8_t", "[1, 4]"),
        ]
        .join("\n"),
        CLAMP_Y,
    );
    assert!(!tensor_graph::checks_its_domain(model(&parsed(&whole))));
    let narrowed = graph_of(
        "PRO-INT",
        &[
            input_requiring("x", "i8_t", "[1, 4]", r#"least="-127" most="127""#),
            port("y", "out", "i8_t", "[1, 4]"),
        ]
        .join("\n"),
        CLAMP_Y,
    );
    assert!(tensor_graph::checks_its_domain(model(&parsed(&narrowed))));
}

/// Two names of a document that are one name in Rust are refused by name
/// rather than printed into a unit that does not compile.
#[test]
fn two_names_one_in_rust_are_refused_by_name() {
    let text = graph(&format!(
        r#"  <sce:op operator="CONST" output="a_b" dtype="i8_t" shape="[1]">1</sce:op>
  <sce:op operator="CONST" output="aB" dtype="i8_t" shape="[1]">2</sce:op>
{CLAMP_Y}"#
    ));
    let why = lowering::signature(model(&parsed(&text)), Language::Rust)
        .expect_err("the statics collide");
    assert_eq!(why, "the CONST a_b and the CONST aB are both `A_B` in Rust");

    // A CONST whose name is a static the unit names itself is held apart.
    let text = graph(&format!(
        r#"  <sce:op operator="CONST" output="sce_least_x" dtype="i8_t" shape="[1]">1</sce:op>
{CLAMP_Y}"#
    ));
    lowering::signature(model(&parsed(&text)), Language::Rust).expect("SCE_LEAST_X_ is apart");
}

/// Each lane spells each elementwise operator of the harness's graph as its
/// operation function computes it: a count of leading zeros of 32 bits, an
/// arithmetic shift rounded from the last bit it drops, a product shifted by
/// 63 within 64 bits, a quotient rounded toward zero where the language's
/// division floors, and a shift whose low bits are read as the type.
#[test]
fn every_lane_spells_each_elementwise_operator() {
    let path = resource_dir().join(format!("{ELEMENTWISE}.scxml"));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    let unit = |language: Language| -> String {
        let output = sce_build::compile_forge_file(&path, language, &[], &options)
            .unwrap_or_else(|e| panic!("the {language:?} lane lowers the graph: {e}"));
        output
            .files
            .into_iter()
            .map(|(_, code)| code)
            .next()
            .expect("one unit")
    };
    let spelled: [(Language, &[&str]); 7] = [
        (
            Language::Rust,
            &[
                "let sce_r: i64 = i64::from((sce_a & 4294967295).leading_zeros()) - 32;",
                "let sce_r: i64 = (sce_a >> sce_b) + if sce_b > 0 { (sce_a >> (sce_b - 1)) & 1 } else { 0 };",
                "let sce_r: i64 = (((sce_a * sce_b) >> 1) + 2305843009213693952) >> 62;",
                "let sce_r: i64 = (sce_a * sce_b + 4) >> 3;",
                "let sce_r: i64 = (((sce_a * sce_b) & 4294967295) ^ 2147483648) - 2147483648;",
                "let sce_r: i64 = (1 - sce_a).clamp(-128, 127);",
                "let sce_r: i64 = if sce_a { sce_b } else { sce_c };",
                "        sce_a != sce_b\n",
            ],
        ),
        (
            Language::C11,
            &[
                "const int64_t sce_scaled = (sce_product < 0 ? ~(~sce_product >> 1) : sce_product >> 1) + 2305843009213693952;",
                "while (sce_bits != 0) {",
                "(sce_a < 0 ? ~(~sce_a >> sce_b) : sce_a >> sce_b) + (sce_b > 0 ? (int64_t)(((uint64_t)sce_a >> (sce_b - 1)) & 1u) : 0)",
                "(((sce_a & 255) << sce_b) & 255) ^ 128) - 128",
            ],
        ),
        (
            Language::Cpp,
            &[
                "const std::int64_t sce_scaled = (sce_product < 0 ? ~(~sce_product >> 1) : sce_product >> 1) + 2305843009213693952;",
                "while (sce_bits != 0) {",
                "(sce_b > 0 ? static_cast<std::int64_t>((static_cast<std::uint64_t>(sce_a) >> (sce_b - 1)) & 1u) : 0)",
            ],
        ),
        (
            Language::Go,
            &[
                "\t\tsce_r := (((sce_a * sce_b) >> 1) + 2305843009213693952) >> 62\n",
                "\t\tfor sce_bits != 0 {\n",
                "\t\t\tsce_r += (sce_a >> (sce_b - 1)) & 1\n",
            ],
        ),
        (
            Language::Kotlin,
            &[
                "((sce_a and 4294967295L).countLeadingZeroBits() - 32).toLong()",
                "((((sce_a and 255L) shl sce_b.toInt()) and 255L) xor 128L) - 128L",
                "val sce_value = 1L - sce_a",
            ],
        ),
        (
            Language::Python,
            &[
                "-(-sce_a // sce_b) if (sce_a < 0) != (sce_b < 0) else sce_a // sce_b",
                "32 - (sce_a & 4294967295).bit_length()",
                "= not sce_a\n",
            ],
        ),
        (
            Language::Swift,
            &[
                "let sce_r: Int64 = Int64((sce_a & 4294967295).leadingZeroBitCount) - 32",
                "let sce_value: Int64 = 1 - sce_a",
                "let sce_r: Int64 = (sce_a >> sce_b) + (sce_b > 0 ? (sce_a >> (sce_b - 1)) & 1 : 0)",
            ],
        ),
    ];
    for (language, lines) in spelled {
        let unit = unit(language);
        for line in lines {
            assert!(unit.contains(line), "{language:?} spells {line:?}:\n{unit}");
        }
    }
}

/// Every lane spells each reduction as a loop along the reduced axis that
/// folds from the value its type starts at, and each conversion of CAST: a
/// truncation as the low bits of the narrower type, a zero extension as the
/// input's bits, a `bool_t` read as whether it is not 0 and written as 1 or 0.
#[test]
fn every_lane_spells_each_reduction_and_cast() {
    let path = resource_dir().join(format!("{REDUCE_CAST}.scxml"));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    let unit = |language: Language| -> String {
        let output = sce_build::compile_forge_file(&path, language, &[], &options)
            .unwrap_or_else(|e| panic!("the {language:?} lane lowers the graph: {e}"));
        output
            .files
            .into_iter()
            .map(|(_, code)| code)
            .next()
            .expect("one unit")
    };
    let spelled: [(Language, &[&str]); 7] = [
        (
            Language::Rust,
            &[
                ".fold(-128, i64::max);",
                ".fold(127, i64::min);",
                "            .sum();\n",
                "(0..3).all(|sce_i| ",
                "(0..2).any(|sce_i| ",
                "let sce_r: i64 = (((sce_a) & 255) ^ 128) - 128;",
                "let sce_r: i64 = (((sce_a) & 65535) ^ 32768) - 32768;",
                "let sce_r: i64 = sce_a & 255;",
                "let sce_r: i64 = if sce_a { 1 } else { 0 };",
                "        sce_a != 0\n",
            ],
        ),
        (
            Language::C11,
            &[
                "int64_t sce_acc = -128;",
                "bool sce_acc = true;",
                "sce_acc = sce_acc && sce_value;",
                "sce_acc += sce_value;",
                "if (sce_value < sce_acc) {",
                "(sce_a & 255);",
                "(sce_a ? 1 : 0);",
                "(sce_a != 0);",
            ],
        ),
        (
            Language::Cpp,
            &[
                "std::int64_t sce_acc = 127;",
                "bool sce_acc = false;",
                "sce_acc = sce_acc || sce_value;",
                "static_cast<std::int64_t>(",
                "(sce_a ? 1 : 0);",
            ],
        ),
        (
            Language::Go,
            &[
                "\t\tsce_acc := int64(-128)\n",
                "\t\t\tsce_acc += sce_value\n",
                "\t\t\tsce_acc = sce_acc && sce_value\n",
                "\t\tsce_r := sce_a & 255\n",
                "\t\tsce_r := sce_a != 0\n",
            ],
        ),
        (
            Language::Kotlin,
            &[
                "var sce_acc = -128L",
                "sce_acc = sce_acc || sce_value",
                "(if (sce_a) 1L else 0L)",
                "(sce_a and 255L)",
            ],
        ),
        (
            Language::Python,
            &[
                "sce_acc = True\n",
                "sce_acc = sce_acc and sce_value",
                "1 if sce_a else 0",
                "sce_a & 255",
            ],
        ),
        (
            Language::Swift,
            &[
                "var sce_acc: Int64 = -128",
                "var sce_acc = false",
                "let sce_r: Int64 = sce_a ? 1 : 0",
                "let sce_r: Int64 = sce_a & 255",
            ],
        ),
    ];
    for (language, lines) in spelled {
        let unit = unit(language);
        for line in lines {
            assert!(unit.contains(line), "{language:?} spells {line:?}:\n{unit}");
        }
    }
}

/// Every lane spells TABLE's lookup: an `i8_t` element's entry at its value
/// plus 128, and an `i16_t` one's at its 9 high bits interpolated toward the
/// next by its 7 low bits, the entry multiplied by 128 rather than shifted.
#[test]
fn every_lane_spells_a_table_lookup() {
    let path = resource_dir().join(format!("{TABLE}.scxml"));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    let unit = |language: Language| -> String {
        let output = sce_build::compile_forge_file(&path, language, &[], &options)
            .unwrap_or_else(|e| panic!("the {language:?} lane lowers the graph: {e}"));
        output
            .files
            .into_iter()
            .map(|(_, code)| code)
            .next()
            .expect("one unit")
    };
    let spelled: [(Language, &[&str]); 7] = [
        (
            Language::Rust,
            &[
                "let sce_t = (sce_a + 128) as usize;",
                "let sce_t = ((sce_a + 32768) >> 7) as usize;",
                "let sce_r: i64 = sce_base * 128 + (sce_next - sce_base) * (sce_a & 127);",
            ],
        ),
        (
            Language::C11,
            &[
                "const size_t sce_t = (size_t)(sce_a + 128);",
                "const size_t sce_u = sce_t + 1;",
                "(sce_base * 128 + (sce_next - sce_base) * (sce_a & 127));",
            ],
        ),
        (
            Language::Cpp,
            &[
                "const std::size_t sce_t = static_cast<std::size_t>((sce_a + 32768) >> 7);",
                "(sce_base * 128 + (sce_next - sce_base) * (sce_a & 127));",
            ],
        ),
        (
            Language::Go,
            &[
                "\t\tsce_t := sce_a + 128\n",
                "\t\tsce_t := (sce_a + 32768) >> 7\n",
                "(sce_base*128 + (sce_next-sce_base)*(sce_a&127))",
            ],
        ),
        (
            Language::Kotlin,
            &[
                "val sce_t = (sce_a + 128L).toInt()",
                "(sce_base * 128L + (sce_next - sce_base) * (sce_a and 127L)).toInt()",
            ],
        ),
        (
            Language::Python,
            &[
                "sce_t = sce_a + 128\n",
                "sce_base * 128 + (sce_next - sce_base) * (sce_a & 127)\n",
            ],
        ),
        (
            Language::Swift,
            &[
                "let sce_t = Int(sce_a + 128)",
                "let sce_r: Int64 = sce_base * 128 + (sce_next - sce_base) * (sce_a & 127)",
            ],
        ),
    ];
    for (language, lines) in spelled {
        let unit = unit(language);
        for line in lines {
            assert!(unit.contains(line), "{language:?} spells {line:?}:\n{unit}");
        }
    }
}

/// Every lane reads a reversed axis from its other end, the index's distance
/// from the axis's last index in the place of the index, and a transposed
/// value at the input's own strides, permuted.
#[test]
fn every_lane_spells_a_reversal_and_a_transposition() {
    let path = resource_dir().join(format!("{LAYOUT}.scxml"));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    for &language in Language::ALL {
        let unit = sce_build::compile_forge_file(&path, language, &[], &options)
            .unwrap_or_else(|e| panic!("the {language:?} lane lowers the graph: {e}"))
            .files
            .into_iter()
            .map(|(_, code)| code)
            .next()
            .expect("one unit");
        // REVERSE of [2, 3] along 1 and along 0, and of [2, 3, 4] along 1;
        // Python's division of an index is `//`.
        let div = if language == Language::Python {
            "//"
        } else {
            "/"
        };
        for line in [
            "(2 - sce_o % 3)]".to_string(),
            format!("(1 - sce_o {div} 3 % 2) * 3]"),
            format!("(2 - sce_o {div} 4 % 3) * 4]"),
        ] {
            assert!(
                unit.contains(&line),
                "{language:?} spells {line:?}:\n{unit}"
            );
        }
    }
}

/// Every lane reads a block, a tiling and a concatenation at the offsets
/// their `shape_t` constants give, the element before an input's first
/// subtracted where a padding or an earlier input of a list comes before it,
/// and pads or picks an input by the element's coordinate.
#[test]
fn every_lane_spells_a_slice_a_pad_a_tile_and_a_concatenation() {
    let path = resource_dir().join(format!("{SHAPE}.scxml"));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    for &language in Language::ALL {
        let unit = sce_build::compile_forge_file(&path, language, &[], &options)
            .unwrap_or_else(|e| panic!("the {language:?} lane lowers the graph: {e}"))
            .files
            .into_iter()
            .map(|(_, code)| code)
            .next()
            .expect("one unit");
        let div = if language == Language::Python {
            "//"
        } else {
            "/"
        };
        for line in [
            // SLICE of [2, 3] from [0, 1]: the block's first element at 1.
            format!("[sce_o {div} 2 * 3 + sce_o % 2 + 1]"),
            // PAD of [2, 3] by one row before and two columns after.
            format!("[sce_o {div} 5 * 3 + sce_o % 5 - 3]"),
            "sce_o % 5 < 3".to_string(),
            // TILE of [2, 2] twice and three times.
            format!("[sce_o {div} 6 % 2 * 2 + sce_o % 2]"),
            // CONCAT of [2, 3], [2, 2] and [2, 3] along 1: the second from 3.
            format!("[sce_o {div} 8 * 2 + sce_o % 8 - 3]"),
            "sce_o % 8 < 5".to_string(),
        ] {
            assert!(
                unit.contains(&line),
                "{language:?} spells {line:?}:\n{unit}"
            );
        }
    }
}

/// A `shape_t` argument is the output of a CONST_SHAPE, written as its text;
/// one read from another value is refused by name, and a graph input or
/// output of `shape_t` by its rule. A list of inputs names values defined
/// above it, written `[a, b]`.
#[test]
fn a_shape_is_a_constant_and_a_list_names_values_above_it() {
    let sliced = |start: &str| {
        graph_of(
            "PRO-INT",
            &[
                port("x", "in", "i8_t", "[2, 3]"),
                port("y", "out", "i8_t", "[2, 2]"),
            ]
            .join("\n"),
            &format!(
                r#"  <sce:op operator="CONST_SHAPE" output="at" dtype="shape_t" shape="[2]">0 1</sce:op>
  <sce:op operator="CONST" output="c" dtype="i32_t" shape="[2]">0 1</sce:op>
  <sce:op operator="CONST_SHAPE" output="extent" dtype="shape_t" shape="[2]">2 2</sce:op>
  <sce:op operator="SLICE" output="y" dtype="i8_t" shape="[2, 2]" input1="x" start="{start}" size="extent"/>"#
            ),
        )
    };
    checked(&sliced("at")).expect("a SLICE of CONST_SHAPE start and size holds");
    let error = refused(&sliced("c")).error;
    assert_eq!(
        code_of(&error),
        DiagnosticCode::TensorGraphArgumentNotConstant
    );
    match validation(error) {
        ValidationError::TensorGraphArgumentNotConstant {
            argument,
            value,
            definer,
            ..
        } => {
            assert_eq!(argument, "start");
            assert_eq!(value, "c");
            assert_eq!(definer, "CONST_SHAPE");
        }
        other => panic!("{other:?}"),
    }

    let shaped_port = graph_of(
        "PRO-INT",
        &[
            port("x", "in", "shape_t", "[2]"),
            port("y", "out", "i8_t", "[1, 4]"),
        ]
        .join("\n"),
        "",
    );
    let (attr, rule) = rule_refused(&shaped_port);
    assert_eq!(attr, "sce:dtype");
    assert!(rule.contains("never of shape_t"), "{rule}");

    let joined = |list: &str| {
        graph_of(
            "PRO-INT",
            &[
                port("x", "in", "i8_t", "[1, 4]"),
                port("y", "out", "i8_t", "[2, 4]"),
            ]
            .join("\n"),
            &format!(
                r#"  <sce:op operator="CONCAT" output="y" dtype="i8_t" shape="[2, 4]" input1="{list}" axis="0"/>"#
            ),
        )
    };
    let read = parsed(&joined("[x, x]"));
    assert_eq!(
        model(&read).ops[0].argument("input1"),
        Some(&TensorArgumentValue::Values(vec!["x".into(), "x".into()]))
    );
    checked(&joined("[x, x]")).expect("two [1, 4] joined along 0 are [2, 4]");
    match validation(refused(&joined("[x, later]")).error) {
        ValidationError::TensorGraphNotAcyclic { value, .. } => assert_eq!(value, "later"),
        other => panic!("{other:?}"),
    }
    let (attr, rule) = rule_refused(&joined("x x"));
    assert_eq!(attr, "input1");
    assert!(rule.contains("a list of the names of values"), "{rule}");
    match validation(
        checked(&joined("[x]"))
            .expect_err("one input of [1, 4] is no [2, 4]")
            .error,
    ) {
        ValidationError::TensorGraphShapeMismatch { condition, .. } => {
            assert_eq!(condition, "CONCAT: ERROR_IF: axis_sum != shape[axis]");
        }
        other => panic!("{other:?}"),
    }
}

/// Every lane reads a gathered element in the row its index gives, the
/// index read as `sce_k`, and a scattered one from the row `sce_i` whose
/// index with its place among that index's rows is the element's row.
#[test]
fn every_lane_spells_a_gather_and_a_scatter() {
    let path = resource_dir().join(format!("{GATHER}.scxml"));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    for &language in Language::ALL {
        let unit = sce_build::compile_forge_file(&path, language, &[], &options)
            .unwrap_or_else(|e| panic!("the {language:?} lane lowers the graph: {e}"))
            .files
            .into_iter()
            .map(|(_, code)| code)
            .next()
            .expect("one unit");
        let div = if language == Language::Python {
            "//"
        } else {
            "/"
        };
        for line in [
            // GATHER of [2, 4, 3] at [2, 2], two rows from each index.
            format!("[sce_o {div} 12 * 12 + sce_o % 6 + sce_k * 3]"),
            format!("[sce_o {div} 6]"),
            // SCATTER of [1, 4, 2] into [1, 5, 2] at [1, 2], two rows each.
            format!("[sce_i {div} 2]"),
            format!(" + sce_i % 2 == sce_o {div} 2"),
            "[sce_o % 2 + sce_i * 2]".to_string(),
        ] {
            assert!(
                unit.contains(&line),
                "{language:?} spells {line:?}:\n{unit}"
            );
        }
    }
}

/// GATHER and SCATTER read `row_count` from a CONST, 1 where it is left
/// out; a graph is admitted only where every index its domain gives reads
/// rows of the value, and where no two indices of a batch can write one row.
#[test]
fn a_gather_or_a_scatter_is_admitted_only_where_no_index_leaves_its_rows() {
    let gathered = |most: i64, row_count: &str| {
        graph_of(
            "PRO-INT",
            &[
                port("x", "in", "i8_t", "[1, 3, 2]"),
                input_requiring(
                    "idx",
                    "i32_t",
                    "[1, 2]",
                    &format!(r#"least="0" most="{most}""#),
                ),
                port("y", "out", "i8_t", "[1, 2, 2]"),
            ]
            .join("\n"),
            &format!(
                r#"  <sce:op operator="GATHER" output="y" dtype="i8_t" shape="[1, 2, 2]" values="x" indices="idx"{row_count}/>"#
            ),
        )
    };
    let read = parsed(&gathered(2, ""));
    assert_eq!(model(&read).ops[0].argument("row_count"), None);
    checked(&gathered(2, "")).expect("every index of [0, 2] reads one of three rows");
    let refusal = checked(&gathered(3, "")).expect_err("the index 3 reads past the rows");
    assert_eq!(
        code_of(&refusal.error),
        DiagnosticCode::TensorGraphUnpredictableReachable
    );
    match validation(refusal.error) {
        ValidationError::TensorGraphUnpredictableReachable {
            condition, witness, ..
        } => {
            assert_eq!(condition, "GATHER: REQUIRE: 0 <= k && (k+row_count) <= K");
            assert_eq!(
                witness.as_deref(),
                Some("x at -128 and idx at 3 in every element")
            );
        }
        other => panic!("{other:?}"),
    }
    match validation(refused(&gathered(2, r#" row_count="x""#)).error) {
        ValidationError::TensorGraphArgumentNotConstant {
            argument, definer, ..
        } => {
            assert_eq!(argument, "row_count");
            assert_eq!(definer, "CONST");
        }
        other => panic!("{other:?}"),
    }

    let scattered = |requires: &str| {
        graph_of(
            "PRO-INT",
            &[
                port("values_in", "in", "i32_t", "[1, 4, 1]"),
                input_requiring("idx", "i32_t", "[1, 2]", requires),
                port("rows", "in", "i32_t", "[1, 2, 1]"),
                port("y", "out", "i32_t", "[1, 4, 1]"),
            ]
            .join("\n"),
            r#"  <sce:op operator="SCATTER" output="y" dtype="i32_t" shape="[1, 4, 1]" values_in="values_in" indices="idx" input="rows"/>"#,
        )
    };
    checked(&scattered(r#"least="0 2" most="1 3""#))
        .expect("the rows of the two indices never meet");
    match validation(
        checked(&scattered(r#"least="0" most="3""#))
            .expect_err("both indices may be 0")
            .error,
    ) {
        ValidationError::TensorGraphUnpredictableReachable {
            condition, witness, ..
        } => {
            assert_eq!(
                condition,
                "SCATTER: REQUIRE: output_modified[n,k+r,c] == false"
            );
            assert!(
                witness
                    .as_deref()
                    .is_some_and(|set| set.contains("idx at 0")),
                "{witness:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// Every lane reads a pooled element at the window's coordinates `sce_y` and
/// `sce_x` of the padded input, moved back by the padding before it and
/// kept where they are of the input; an average whose windows hold different
/// numbers of elements picks its scale by the window's place.
#[test]
fn every_lane_spells_a_pool() {
    let path = resource_dir().join(format!("{POOL}.scxml"));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    for &language in Language::ALL {
        let unit = sce_build::compile_forge_file(&path, language, &[], &options)
            .unwrap_or_else(|e| panic!("the {language:?} lane lowers the graph: {e}"))
            .files
            .into_iter()
            .map(|(_, code)| code)
            .next()
            .expect("one unit");
        let (div, and) = match language {
            Language::Python => ("//", "and"),
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::C11
            | Language::Swift => ("/", "&&"),
        };
        let mut lines = vec![
            // AVG_POOL2D of [1, 5, 5, 2] by a kernel of 3, a stride of 2 and
            // a padding of 1 around: the windows begin at twice the row and
            // the column, and the scale is picked by the window's place.
            "[sce_o % 2 + sce_y * 10 + sce_x * 2 - 12]".to_string(),
            format!("sce_o {div} 6 * 2"),
            format!("sce_o {div} 2 % 3 * 2"),
            format!("sce_o {div} 2"),
            "1908874355".to_string(),
            // MAX_POOL2D of the same input padded after it alone.
            "[sce_o % 2 + sce_y * 10 + sce_x * 2]".to_string(),
            "sce_y < 5".to_string(),
            // AVG_POOL2D of [2, 4, 4, 1] by whole windows of 4 elements:
            // one scale.
            format!("[sce_o {div} 4 * 16 + sce_y * 4 + sce_x]"),
            "1073741825".to_string(),
            // MAX_POOL2D of the same input padded around.
            format!("[sce_o {div} 16 * 16 + sce_y * 4 + sce_x - 5]"),
        ];
        lines.push(if language == Language::Rust {
            "if (1..6).contains(&sce_y) && (1..6).contains(&sce_x)".to_string()
        } else {
            format!("sce_y >= 1 {and} sce_y < 6 {and} sce_x >= 1 {and} sce_x < 6")
        });
        for line in lines {
            assert!(
                unit.contains(&line),
                "{language:?} spells {line:?}:\n{unit}"
            );
        }
    }
}

/// A pooling operator is held to its check, and AVG_POOL2D's sum to
/// `i32_t` over the graph's domain: a window of 257 by 257 `i16_t`
/// elements may sum past it, and the input at its least shows it.
#[test]
fn a_pool_is_admitted_only_where_its_window_and_its_sum_hold() {
    let pooled = |dtype: &str, shape: &str, zero: &str, window: &str, output: &str| {
        graph_of(
            "PRO-INT",
            &[
                port("x", "in", dtype, shape),
                port("y", "out", dtype, output),
            ]
            .join("\n"),
            &format!(
                r#"  <sce:op operator="CONST" output="zp" dtype="{dtype}" shape="[1]">{zero}</sce:op>
  <sce:op operator="AVG_POOL2D" output="y" dtype="{dtype}" shape="{output}" input="x" input_zp="zp" output_zp="zp" {window}/>"#
            ),
        )
    };
    let fits = r#"kernel="[2, 2]" stride="[2, 2]" pad="[0, 0, 0, 0]""#;
    let read = parsed(&pooled("i16_t", "[1, 4, 4, 1]", "0", fits, "[1, 2, 2, 1]"));
    assert_eq!(model(&read).extensions, ["EXT-INT16"]);
    assert_eq!(
        model(&read).ops[1].argument("kernel"),
        Some(&TensorArgumentValue::Integers(vec![2, 2]))
    );
    checked(&pooled("i16_t", "[1, 4, 4, 1]", "0", fits, "[1, 2, 2, 1]"))
        .expect("an average of four i16_t elements holds");
    match validation(
        checked(&pooled("i16_t", "[1, 4, 4, 1]", "1", fits, "[1, 2, 2, 1]"))
            .expect_err("an i16_t zero point is 0")
            .error,
    ) {
        ValidationError::TensorGraphShapeMismatch { element, condition } => {
            assert_eq!(element, "<sce:op output=\"y\">");
            assert_eq!(
                condition,
                "AVG_POOL2D: ERROR_IF: !is_same<in_out_t,i8_t>() && input_zp != 0"
            );
        }
        other => panic!("{other:?}"),
    }
    match validation(
        checked(&pooled(
            "i8_t",
            "[1, 4, 4, 1]",
            "0",
            r#"kernel="[2, 2]" stride="[2, 2]" pad="[2, 0, 0, 0]""#,
            "[1, 3, 2, 1]",
        ))
        .expect_err("a padding of the kernel holds no element of the input")
        .error,
    ) {
        ValidationError::TensorGraphShapeMismatch { condition, .. } => {
            assert_eq!(
                condition,
                "AVG_POOL2D: ERROR_IF: pad_top >= kernel_y || pad_bottom >= kernel_y"
            );
        }
        other => panic!("{other:?}"),
    }

    let wide = pooled(
        "i16_t",
        "[1, 257, 257, 1]",
        "0",
        r#"kernel="[257, 257]" stride="[1, 1]" pad="[0, 0, 0, 0]""#,
        "[1, 1, 1, 1]",
    );
    let refusal = checked(&wide).expect_err("the sum of the window may leave i32_t");
    assert_eq!(
        code_of(&refusal.error),
        DiagnosticCode::TensorGraphUnpredictableReachable
    );
    match validation(refusal.error) {
        ValidationError::TensorGraphUnpredictableReachable {
            condition, witness, ..
        } => {
            assert_eq!(
                condition,
                "AVG_POOL2D: REQUIRE: apply_add_s: a + b is a value of in_t"
            );
            assert_eq!(witness.as_deref(), Some("x at -32768 in every element"));
        }
        other => panic!("{other:?}"),
    }

    let greatest = graph_of(
        "PRO-INT",
        &[
            port("x", "in", "i16_t", "[1, 257, 257, 1]"),
            port("y", "out", "i16_t", "[1, 1, 1, 1]"),
        ]
        .join("\n"),
        r#"  <sce:op operator="MAX_POOL2D" output="y" dtype="i16_t" shape="[1, 1, 1, 1]" input="x" kernel="[257, 257]" stride="[1, 1]" pad="[0, 0, 0, 0]"/>"#,
    );
    checked(&greatest).expect("the greatest element of a window needs no sum");
}

/// Every lane sums a convolution over the taps `sce_t` of each element's
/// window: a coordinate of the padded input is the window's start plus the
/// tap's reach, or for TRANSPOSE_CONV2D the output's moved by the origin less
/// the tap's, read where it is of the input.
#[test]
fn every_lane_spells_a_convolution() {
    let path = resource_dir().join(format!("{CONV}.scxml"));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    for &language in Language::ALL {
        let unit = sce_build::compile_forge_file(&path, language, &[], &options)
            .unwrap_or_else(|e| panic!("the {language:?} lane lowers the graph: {e}"))
            .files
            .into_iter()
            .map(|(_, code)| code)
            .next()
            .expect("one unit");
        let (div, and) = match language {
            Language::Python => ("//", "and"),
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::C11
            | Language::Swift => ("/", "&&"),
        };
        let mut lines = vec![
            // CONV2D of 3 by 3 padded by 1 around: the tap is the window's
            // row by 6, its column by 2 and the input channel.
            format!("sce_o {div} 12 + sce_t {div} 6"),
            format!("sce_o {div} 3 % 4 + sce_t {div} 2 % 3"),
            "[sce_y * 8 + sce_x * 2 + sce_t % 2 - 10]".to_string(),
            "[sce_o % 3 * 18 + sce_t]".to_string(),
            // DEPTHWISE_CONV2D: the input channel is the output's by 2.
            format!("[sce_o {div} 2 % 2 + sce_y * 8 + sce_x * 2 - 10]"),
            "[sce_o % 4 + sce_t * 4]".to_string(),
            // TRANSPOSE_CONV2D by a stride of 2 with an out_pad of -1.
            format!("sce_o {div} 16 + 3 - sce_t {div} 6"),
            format!("[sce_y {div} 2 * 8 + sce_x {div} 2 * 2 + sce_t % 2 - 10]"),
            // CONV3D: the depth first.
            format!("sce_o {div} 12 + sce_t {div} 4"),
            "[sce_d * 9 + sce_y * 3 + sce_x - 9]".to_string(),
        ];
        if language == Language::Rust {
            lines.push("(1..5).contains(&sce_y) && (1..5).contains(&sce_x)".to_string());
            lines.push("(2..10).contains(&sce_y) && sce_y % 2 == 0".to_string());
            lines.push(".sum::<i32>()".to_string());
        } else {
            lines.push(format!(
                "sce_y >= 1 {and} sce_y < 5 {and} sce_x >= 1 {and} sce_x < 5"
            ));
            lines.push(format!("sce_y >= 2 {and} sce_y < 10 {and} sce_y % 2 == 0"));
        }
        for line in lines {
            assert!(
                unit.contains(&line),
                "{language:?} spells {line:?}:\n{unit}"
            );
        }
    }
}

/// A convolution is held to its check, and its sum to `acc_t` over the
/// graph's domain: its mode's extension is the input's or the weight's, and
/// a window of more taps than `i32_t` sums may leave it.
#[test]
fn a_convolution_is_admitted_only_where_its_window_and_its_sum_hold() {
    let convolved = |dtype: &str, weight: &str, acc: &str, zero: &str, channels: usize| {
        graph_of(
            "PRO-INT",
            &[
                port("x", "in", dtype, &format!("[1, 1, 1, {channels}]")),
                port("w", "in", weight, &format!("[1, 1, 1, {channels}]")),
                port("y", "out", acc, "[1, 1, 1, 1]"),
            ]
            .join("\n"),
            &format!(
                r#"  <sce:op operator="CONST" output="zp" dtype="{dtype}" shape="[1]">{zero}</sce:op>
  <sce:op operator="CONST" output="wzp" dtype="{weight}" shape="[1]">0</sce:op>
  <sce:op operator="CONST" output="b" dtype="{acc}" shape="[1]">0</sce:op>
  <sce:op operator="CONV2D" output="y" dtype="{acc}" shape="[1, 1, 1, 1]" input="x" weight="w" bias="b" input_zp="zp" weight_zp="wzp" pad="[0, 0, 0, 0]" stride="[1, 1]" dilation="[1, 1]"/>"#
            ),
        )
    };
    let wide = parsed(&convolved("i16_t", "i8_t", "i48_t", "0", 4));
    assert_eq!(model(&wide).extensions, ["EXT-INT16"]);
    let narrow = parsed(&convolved("i8_t", "i4_t", "i32_t", "0", 4));
    assert_eq!(model(&narrow).extensions, ["EXT-INT4"]);
    checked(&convolved("i8_t", "i8_t", "i32_t", "-3", 4))
        .expect("a sum of four products of i8_t holds");
    checked(&convolved("i16_t", "i8_t", "i48_t", "0", 4))
        .expect("a sum of four products of i16_t by i8_t holds");
    match validation(
        checked(&convolved("i16_t", "i8_t", "i48_t", "1", 4))
            .expect_err("an i16_t zero point is 0")
            .error,
    ) {
        ValidationError::TensorGraphShapeMismatch { element, condition } => {
            assert_eq!(element, "<sce:op output=\"y\">");
            assert_eq!(
                condition,
                "CONV2D: ERROR_IF: !is_same<in_t,i8_t>() && input_zp != 0"
            );
        }
        other => panic!("{other:?}"),
    }
    match validation(
        checked(&convolved("i8_t", "i8_t", "i16_t", "0", 4))
            .expect_err("a CONV2D of i8_t sums in i32_t")
            .error,
    ) {
        ValidationError::TensorGraphShapeMismatch { condition, .. } => {
            assert_eq!(
                condition,
                "CONV2D: the argument table: output and bias are of out_t, the acc_t of the mode"
            );
        }
        other => panic!("{other:?}"),
    }

    // 131072 taps of 128 times 128 each reach 1 << 31.
    let many = convolved("i8_t", "i8_t", "i32_t", "0", 131_072);
    let refusal = checked(&many).expect_err("the sum of the window may leave i32_t");
    assert_eq!(
        code_of(&refusal.error),
        DiagnosticCode::TensorGraphUnpredictableReachable
    );
    match validation(refusal.error) {
        ValidationError::TensorGraphUnpredictableReachable { condition, .. } => {
            assert_eq!(
                condition,
                "CONV2D: REQUIRE: apply_add_s: a + b is a value of in_t"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// Every lane samples a RESIZE's rows and columns on the input's: the
/// sample, its quotient by the scale's numerator held to the input, and for
/// BILINEAR the four elements around the position each by its weight.
#[test]
fn every_lane_spells_a_resize() {
    let path = resource_dir().join(format!("{RESIZE}.scxml"));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    for &language in Language::ALL {
        let unit = sce_build::compile_forge_file(&path, language, &[], &options)
            .unwrap_or_else(|e| panic!("the {language:?} lane lowers the graph: {e}"))
            .files
            .into_iter()
            .map(|(_, code)| code)
            .next()
            .expect("one unit");
        let div = if language == Language::Python {
            "//"
        } else {
            "/"
        };
        let (lift, cap) = match language {
            Language::Rust => ("sce_yq.max(1) - 1", "sce_xl.min(3)"),
            Language::C11 | Language::Cpp => {
                ("(sce_yq > 1 ? sce_yq : 1) - 1", "(sce_xl < 3 ? sce_xl : 3)")
            }
            Language::Kotlin => ("maxOf(sce_yq, 1) - 1", "minOf(sce_xl, 3)"),
            // Swift calls its standard library by its module.
            Language::Swift => ("Swift.max(sce_yq, 1) - 1", "Swift.min(sce_xl, 3)"),
            Language::Go | Language::Python => ("max(sce_yq, 1) - 1", "min(sce_xl, 3)"),
        };
        let lines = [
            // NEAREST_NEIGHBOR doubling from 3 quarters of a row before the
            // first: the row before the quotient held at 0.
            format!("sce_o {div} 16 * 2 + 3"),
            format!("sce_ys {div} 4"),
            lift.to_string(),
            format!("sce_o {div} 2 % 8 * 2 + 5"),
            "[sce_o % 2 + sce_y * 8 + sce_x * 2]".to_string(),
            // BILINEAR: the four elements around the position.
            format!("sce_o {div} 12 + 2"),
            "[sce_o % 2 + sce_y1 * 8 + sce_x0 * 2]".to_string(),
            // NEAREST_NEIGHBOR of a unit of 1 along the rows, the columns
            // held at the input's last.
            "sce_o % 3 * 3 + 4".to_string(),
            cap.to_string(),
            "[sce_y * 4 + sce_x]".to_string(),
        ];
        for line in lines {
            assert!(
                unit.contains(&line),
                "{language:?} spells {line:?}:\n{unit}"
            );
        }
    }
}

/// RESIZE's mode is a name of `resize_mode_t`, its `shape_t` arguments the
/// outputs of a CONST_SHAPE; an input of `i16_t` asks EXT-INT16, and its
/// check and its page hold what the graph writes.
#[test]
fn a_resize_is_admitted_only_where_its_scale_and_its_extents_hold() {
    let resized = |dtype: &str, out: &str, mode: &str, scale: &str| {
        graph_of(
            "PRO-INT",
            &[
                port("x", "in", dtype, "[1, 2, 2, 1]"),
                port("y", "out", out, "[1, 3, 3, 1]"),
            ]
            .join("\n"),
            &format!(
                r#"  <sce:op operator="CONST_SHAPE" output="scale" dtype="shape_t" shape="[4]">{scale}</sce:op>
  <sce:op operator="CONST_SHAPE" output="offset" dtype="shape_t" shape="[2]">0 0</sce:op>
  <sce:op operator="CONST_SHAPE" output="border" dtype="shape_t" shape="[2]">0 0</sce:op>
  <sce:op operator="RESIZE" output="y" dtype="{out}" shape="[1, 3, 3, 1]" input="x" scale="scale" offset="offset" border="border" mode="{mode}"/>"#
            ),
        )
    };
    let read = parsed(&resized("i16_t", "i16_t", "NEAREST_NEIGHBOR", "2 1 2 1"));
    assert_eq!(model(&read).extensions, ["EXT-INT16"]);
    assert_eq!(
        model(&read).ops[3].argument("mode"),
        Some(&TensorArgumentValue::ResizeMode("NEAREST_NEIGHBOR".into()))
    );
    let page = sce_build::forge::pseudo::render(&read.document).expect("a tensor graph renders");
    assert!(page.contains("mode: NEAREST_NEIGHBOR"), "{page}");
    checked(&resized("i8_t", "i32_t", "BILINEAR", "2 1 2 1"))
        .expect("a BILINEAR of i8_t into i32_t holds");
    let (attr, allowed) =
        match validation(refused(&resized("i8_t", "i8_t", "BICUBIC", "2 1 2 1")).error) {
            ValidationError::InvalidAttribute { attr, allowed, .. } => (attr, allowed),
            other => panic!("{other:?}"),
        };
    assert_eq!(attr, "mode");
    assert_eq!(allowed, ["NEAREST_NEIGHBOR", "BILINEAR"]);
    match validation(
        checked(&resized("i8_t", "i8_t", "NEAREST_NEIGHBOR", "2 3 2 1"))
            .expect_err("a row count of 3 by a scale of 2 over 3 is no whole count")
            .error,
    ) {
        ValidationError::TensorGraphShapeMismatch { element, condition } => {
            assert_eq!(element, "<sce:op output=\"y\">");
            assert_eq!(
                condition,
                "RESIZE: ERROR_IF: idiv_check((IH - 1) * scale_y_n - offset_y + border_y, \
                 scale_y_d): input1 % input2 != 0"
            );
        }
        other => panic!("{other:?}"),
    }
    match validation(
        checked(&resized("i8_t", "i8_t", "BILINEAR", "2 1 2 1"))
            .expect_err("a BILINEAR of i8_t writes i32_t")
            .error,
    ) {
        ValidationError::TensorGraphShapeMismatch { condition, .. } => {
            assert!(
                condition.starts_with("RESIZE: the argument table: "),
                "{condition}"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// The oracle of the numerical harness (`tensor_graphs` of
/// tests/forge/conformance/numerical_reference.json), which every lane that
/// lowers a tensor graph is held to bit for bit, is the reference evaluator's
/// on every case of every graph: each case's outputs are what it computes,
/// and each case that fails gives an input outside the domain.
#[test]
fn every_case_of_the_oracle_is_the_reference_evaluators() {
    let oracle_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/conformance/numerical_reference.json");
    let oracle: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&oracle_path).expect("the oracle reads"))
            .expect("the oracle is JSON");
    // Each graph of the oracle and the least numbers of its cases that
    // compute outputs and that fail, a floor so an oracle that lost its
    // cases does not pass on none.
    let floors = [
        (MLP, 20, 3),
        (ELEMENTWISE, 12, 4),
        (REDUCE_CAST, 5, 2),
        (TABLE, 5, 2),
        (LAYOUT, 5, 2),
        (SHAPE, 5, 2),
        (GATHER, 5, 2),
        (POOL, 5, 0),
        (CONV, 5, 0),
        (RESIZE, 5, 0),
    ];
    let mut graphs: Vec<&str> = oracle["tensor_graphs"]
        .as_object()
        .expect("the oracle states its graphs")
        .keys()
        .map(String::as_str)
        .collect();
    graphs.sort_unstable();
    let mut floored: Vec<&str> = floors.iter().map(|&(graph, _, _)| graph).collect();
    floored.sort_unstable();
    assert_eq!(graphs, floored, "every graph of the oracle has its floors");
    for (graph, least_computed, least_refused) in floors {
        let (computed, refused) = oracle_cases_hold(&oracle, graph);
        assert!(
            computed >= least_computed,
            "{graph}: only {computed} cases compute outputs"
        );
        assert!(
            refused >= least_refused,
            "{graph}: only {refused} cases fail"
        );
    }
}

/// Each case of the graph `name` in the oracle held to the reference
/// evaluator, and the numbers of its cases that compute outputs and that
/// fail.
fn oracle_cases_hold(oracle: &serde_json::Value, name: &str) -> (usize, usize) {
    let cases = oracle["tensor_graphs"][name]["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("{name}: the oracle states the graph's cases"));
    let label = format!("{name}.scxml");
    let text = std::fs::read_to_string(resource_dir().join(&label))
        .unwrap_or_else(|e| panic!("{name}: the graph reads: {e}"));
    let parsed = parse_forge_with_imports(
        &text,
        DocumentLabel {
            identifier: name,
            diagnostic_label: &label,
        },
    )
    .unwrap_or_else(|e| panic!("{name}: the graph is read: {e:?}"))
    .expect("a forge document");
    let constants = tensor_graph::checked(&parsed, &resource_dir(), &label)
        .unwrap_or_else(|e| panic!("{name}: the graph is admitted: {e:?}"))
        .expect("a tensor graph");
    let graph = model(&parsed);

    let elements = |value: &serde_json::Value, at: usize| -> Vec<i64> {
        value
            .as_array()
            .unwrap_or_else(|| panic!("{name} case {at}: {value} is an array"))
            .iter()
            .map(|element| {
                element
                    .as_i64()
                    .unwrap_or_else(|| panic!("{name} case {at}: {element} is an integer"))
            })
            .collect()
    };
    let (mut computed, mut refused) = (0, 0);
    for (at, case) in cases.iter().enumerate() {
        let inputs: BTreeMap<String, Vec<i64>> = case["inputs"]
            .as_object()
            .unwrap_or_else(|| panic!("{name} case {at}: the inputs are an object"))
            .iter()
            .map(|(input, value)| (input.clone(), elements(value, at)))
            .collect();
        let evaluated = tensor_graph::evaluate_graph(graph, &constants, &inputs)
            .unwrap_or_else(|why| panic!("{name} case {at}: {why}"));
        match (case.get("fails"), evaluated) {
            (Some(failure), Evaluation::OutsideDomain(_)) => {
                assert_eq!(failure, "precondition", "{name} case {at}");
                refused += 1;
            }
            (None, Evaluation::Outputs(outputs)) => {
                let stated: BTreeMap<String, Vec<i64>> = case["outputs"]
                    .as_object()
                    .unwrap_or_else(|| panic!("{name} case {at}: the outputs are an object"))
                    .iter()
                    .map(|(output, value)| (output.clone(), elements(value, at)))
                    .collect();
                assert_eq!(outputs, stated, "{name} case {at}: {}", case["note"]);
                computed += 1;
            }
            (fails, evaluated) => {
                panic!("{name} case {at}: the oracle states {fails:?}, the evaluator {evaluated:?}")
            }
        }
    }
    (computed, refused)
}
