// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The kind `tensor-graph` (docs/adr/0177): one exact integer function,
//! written as TOSA's operator graph, whose meaning is the function TOSA 1.1.0's
//! integer profile defines for it.
//!
//! What the document alone decides is asked of it by its reader
//! (`forge::parser`): the admitted profile, data types, operators and
//! rounding modes, one definition per value, every value read after it is
//! defined, every compile time constant the output of a CONST and each graph
//! output of its value's type and shape. What needs the document's directory
//! is asked here ([`check`]): each constant built from its text or from the
//! bytes of its file, held to the file's digest, and each operator held to its
//! check in the reference evaluator (`sce-tensor-graph-reference`), which
//! reads its arguments' types, its attributes and its compile time constants
//! and never an element of a graph input. No backend lowers a tensor graph
//! yet, so every backend refuses to generate one by name
//! ([`document_ungenerated`]).

use std::collections::BTreeMap;
use std::path::Path;

use sce_tensor_graph_reference::admission::{self, Admission};
use sce_tensor_graph_reference::{
    check_add, check_argmax, check_clamp, check_constant, check_identity, check_matmul,
    check_rescale, check_reshape, DType, Invalid, Operator, Rescale, RoundingMode, Tensor,
    TensorType,
};
use sha2::{Digest as _, Sha256};

use crate::forge::error::{ForgeError, GenerateError, Located, ValidationError};
use crate::forge::model::{
    ForgeDocument, ParsedForge, TensorArgumentValue, TensorConstant, TensorGraphModel, TensorOp,
};

/// Why every backend refuses to generate a tensor graph.
pub const NOT_GENERATED: &str = "a tensor graph is read and checked on every backend, and no \
                                 backend lowers one yet: the Rust lane is the first to \
                                 (docs/adr/0177, D9 and the order of work, step 6)";

/// The refusal of a tensor graph by a backend: the document is read and
/// checked, and generating it is refused by name
/// (`generate/unsupported-feature`), as an inductive document is
/// (docs/adr/0164, D13).
pub fn document_ungenerated(m: &TensorGraphModel) -> GenerateError {
    GenerateError::unsupported_at(
        format!("tensor-graph '{}': {NOT_GENERATED}", m.name),
        m.source_location.clone(),
    )
}

/// Hold the tensor graph `parsed` is, read in `document` whose files resolve
/// against `base_dir`, to its constants and to each operator's check
/// (docs/adr/0177, D5). A document of any other kind passes.
pub fn check(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
) -> Result<(), Located<ForgeError>> {
    match &parsed.document {
        ForgeDocument::TensorGraph(model) => check_graph(model, base_dir, document),
        _ => Ok(()),
    }
}

/// Each operator of `model` in document order, against the types of the
/// values above it and the constants the CONSTs above it hold.
fn check_graph(
    model: &TensorGraphModel,
    base_dir: &Path,
    document: &str,
) -> Result<(), Located<ForgeError>> {
    let mut types: BTreeMap<&str, TensorType<'_>> = model
        .inputs
        .iter()
        .map(|port| {
            (
                port.name.as_str(),
                TensorType {
                    dtype: dtype_of(&port.dtype),
                    shape: &port.shape,
                },
            )
        })
        .collect();
    let mut constants: BTreeMap<&str, Tensor> = BTreeMap::new();
    for op in &model.ops {
        let element = format!("<sce:op output=\"{}\">", op.output);
        let at = |error: ForgeError| Located::new(error, document, op.source_line, None);
        let refused = |invalid: Invalid| {
            at(ValidationError::TensorGraphShapeMismatch {
                element: element.clone(),
                condition: invalid.to_string(),
            }
            .into())
        };
        let output = TensorType {
            dtype: dtype_of(&op.dtype),
            shape: &op.shape,
        };
        let input = |name: &str| match op.argument(name) {
            Some(TensorArgumentValue::Value(value)) => types[value.as_str()],
            _ => unreachable!("the parser held {name} of {} to a value", op.operator),
        };
        let constant = |name: &str| match op.argument(name) {
            Some(TensorArgumentValue::Value(value)) => &constants[value.as_str()],
            _ => unreachable!("the parser held {name} of {} to a CONST", op.operator),
        };
        let checked = match operator_of(&op.operator) {
            Operator::Const => {
                let tensor = constant_of(op, &element, base_dir).map_err(at)?;
                let checked = check_constant(tensor.tensor_type(), output);
                constants.insert(op.output.as_str(), tensor);
                checked
            }
            Operator::Identity => check_identity(input("input1"), output),
            Operator::Reshape => check_reshape(input("input1"), output),
            Operator::Add => check_add(input("input1"), input("input2"), output),
            Operator::Clamp => check_clamp(
                input("input"),
                output,
                integer(op, "min_val"),
                integer(op, "max_val"),
            ),
            Operator::Matmul => check_matmul(
                input("A"),
                input("B"),
                constant("A_zp"),
                constant("B_zp"),
                output,
            ),
            Operator::Rescale => check_rescale(
                input("input"),
                output,
                &Rescale {
                    multiplier: constant("multiplier"),
                    shift: constant("shift"),
                    input_zp: constant("input_zp"),
                    output_zp: constant("output_zp"),
                    scale32: boolean(op, "scale32"),
                    rounding_mode: rounding_of(op),
                    per_channel: boolean(op, "per_channel"),
                    input_unsigned: boolean(op, "input_unsigned"),
                    output_unsigned: boolean(op, "output_unsigned"),
                },
            ),
            Operator::Argmax => {
                let axis =
                    i32::try_from(integer(op, "axis")).expect("the parser held axis to an i32_t");
                check_argmax(input("input"), axis, output)
            }
        };
        checked.map_err(refused)?;
        types.insert(op.output.as_str(), output);
    }
    Ok(())
}

/// The tensor a CONST holds: its written values, or its file's bytes, held to
/// their digest, in the layout of its type and shape.
fn constant_of(op: &TensorOp, element: &str, base_dir: &Path) -> Result<Tensor, ForgeError> {
    let dtype = dtype_of(&op.dtype);
    let built = match &op.constant {
        Some(TensorConstant::Inline { values }) => Tensor::new(dtype, &op.shape, values.clone()),
        Some(TensorConstant::File { src, sha256 }) => {
            let path = base_dir.join(src);
            let bytes = crate::confine::read(&path).map_err(|source| ForgeError::Io {
                path: path.clone(),
                source,
            })?;
            let computed = format!("{:x}", Sha256::digest(&bytes));
            if computed != *sha256 {
                return Err(ValidationError::TensorGraphConstantDigestMismatch {
                    element: element.into(),
                    path: src.clone(),
                    declared: sha256.clone(),
                    computed,
                }
                .into());
            }
            Tensor::from_bytes(dtype, &op.shape, &bytes)
        }
        None => unreachable!("the parser gave every CONST its values"),
    };
    built.map_err(|invalid| {
        ValidationError::TensorGraphShapeMismatch {
            element: element.into(),
            condition: Invalid {
                operator: invalid.operator.or(Some(Operator::Const)),
                ..invalid
            }
            .to_string(),
        }
        .into()
    })
}

/// The data type the parser admitted under `name`.
fn dtype_of(name: &str) -> DType {
    match admission::data_type(name) {
        Admission::Admitted(dtype) => dtype,
        _ => unreachable!("the parser admitted the data type {name}"),
    }
}

/// The operator the parser admitted under `name`.
fn operator_of(name: &str) -> Operator {
    match admission::operator(name) {
        Admission::Admitted(operator) => operator,
        _ => unreachable!("the parser admitted the operator {name}"),
    }
}

/// The integer attribute `name` of `op`.
fn integer(op: &TensorOp, name: &str) -> i64 {
    match op.argument(name) {
        Some(TensorArgumentValue::Integer(value)) => *value,
        _ => unreachable!("the parser held {name} of {} to an integer", op.operator),
    }
}

/// The `bool_t` attribute `name` of `op`.
fn boolean(op: &TensorOp, name: &str) -> bool {
    match op.argument(name) {
        Some(TensorArgumentValue::Bool(value)) => *value,
        _ => unreachable!("the parser held {name} of {} to a bool_t", op.operator),
    }
}

/// RESCALE's rounding mode.
fn rounding_of(op: &TensorOp) -> RoundingMode {
    match op.argument("rounding_mode") {
        Some(TensorArgumentValue::RoundingMode(name)) => match admission::rounding_mode(name) {
            Admission::Admitted(mode) => mode,
            _ => unreachable!("the parser admitted the rounding mode {name}"),
        },
        _ => unreachable!("the parser held RESCALE's rounding_mode"),
    }
}
