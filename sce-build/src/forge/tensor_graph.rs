// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The kind `tensor-graph` (docs/adr/0177): one exact integer function,
//! written as TOSA's operator graph, whose meaning is the function TOSA 1.1.0's
//! integer profile defines for it.
//!
//! What the document alone decides is asked of it by its reader
//! (`forge::parser`): the admitted profile, data types, operators and
//! rounding modes, one definition per value, every value read after it is
//! defined, every compile time constant the output of a CONST (a `shape_t`
//! one of a CONST_SHAPE) and each graph
//! output of its value's type and shape. What needs the document's directory
//! is asked here ([`check`]): each constant built from its text or from the
//! bytes of its file, held to the file's digest, and each operator held to its
//! check in the reference evaluator (`sce-tensor-graph-reference`), which
//! reads its arguments' types, its attributes and its compile time constants
//! and never an element of a graph input. Then each operator's `REQUIRE`s,
//! the obligations of D2, are discharged over the graph's domain, every value
//! of each input's data type or what its `<sce:requires>` narrows it to (D7),
//! listed for each operator by [`obligations`]: the bounds of every value the graph
//! computes are derived operator by operator by the reference evaluator's
//! interval analysis (`sce_tensor_graph_reference::bounds`), and an operator
//! whose `REQUIRE` they do not show to hold is refused, with an input that
//! fails it where a search of the extreme inputs finds one ([`witness`]). The
//! lanes of `codegen_matrix::TENSOR_GRAPH_BACKENDS`, every backend's, lower a
//! graph it admits ([`lowering`]), from the constants [`checked`] built.

use std::collections::BTreeMap;
use std::path::Path;

use sce_tensor_graph_reference as reference;
use sce_tensor_graph_reference::admission::{self, Admission, Role};
use sce_tensor_graph_reference::bounds::{self, Bounds, Interval};
use sce_tensor_graph_reference::{
    check_argmax, check_avg_pool2d, check_cast, check_clamp, check_concat, check_const_shape,
    check_constant, check_convolution, check_elementwise, check_gather, check_identity,
    check_matmul, check_max_pool2d, check_pad, check_reduce, check_rescale, check_reshape,
    check_resize, check_reverse, check_scatter, check_slice, check_table, check_tile,
    check_transpose, tensor_size, Convolve, DType, Elementwise, Invalid, Operator, Reduction,
    Rescale, ResizeMode, RoundingMode, Tensor, TensorType, Window,
};
use sha2::{Digest as _, Sha256};

use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::forge::model::{
    ForgeDocument, ParsedForge, TensorArgumentValue, TensorConstant, TensorDomain,
    TensorGraphModel, TensorOp, TensorPort,
};

pub mod lowering;

/// Hold the tensor graph `parsed` is, read in `document` whose files resolve
/// against `base_dir`, to its constants and to each operator's check
/// (docs/adr/0177, D5). A document of any other kind passes.
pub fn check(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
) -> Result<(), Located<ForgeError>> {
    checked(parsed, base_dir, document).map(|_| ())
}

/// [`check`], and the constants of the graph it admits: what a lane that
/// lowers the graph prints its CONSTs and compile time constants from, the
/// bytes of a constant's file read once, where the document's directory is
/// known. `None` for a document of any other kind.
pub fn checked(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
) -> Result<Option<Constants>, Located<ForgeError>> {
    match &parsed.document {
        ForgeDocument::TensorGraph(model) => {
            let tensors = check_graph(model, base_dir, document)?;
            Ok(Some(Constants {
                graph: model.name.clone(),
                tensors: tensors
                    .into_iter()
                    .map(|(name, tensor)| (name.to_string(), tensor))
                    .collect(),
            }))
        }
        _ => Ok(None),
    }
}

/// The constants of a tensor graph [`checked`] admitted: the tensor each
/// CONST holds, by the value it defines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Constants {
    graph: String,
    tensors: BTreeMap<String, Tensor>,
}

impl Constants {
    /// The name of the graph the constants are of.
    pub fn graph(&self) -> &str {
        &self.graph
    }

    /// The tensor the CONST that defines `value` holds.
    pub fn of(&self, value: &str) -> Option<&Tensor> {
        self.tensors.get(value)
    }

    /// The constants borrowed by name, as the operators read them.
    fn by_name(&self) -> BTreeMap<&str, Tensor> {
        self.tensors
            .iter()
            .map(|(name, tensor)| (name.as_str(), tensor.clone()))
            .collect()
    }
}

/// What the function a tensor graph is gives for one input of each graph
/// input (docs/adr/0177, D7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evaluation {
    /// Each graph output's elements in row-major order, by its name.
    Outputs(BTreeMap<String, Vec<i64>>),
    /// The graph input of that name has an element outside its domain, which
    /// a generated function refuses at its entry.
    OutsideDomain(String),
}

/// The function `model` is, evaluated by the reference evaluator on
/// `inputs`, each graph input's elements in row-major order by its name
/// (docs/adr/0177, D9): the oracle a lane that lowers the graph is held to.
/// Refused where an input is missing, of another number of elements, or has
/// an element that is no value of its type, or where an operator refuses
/// what it is given, which [`check`] proves cannot happen on the domain.
pub fn evaluate_graph(
    model: &TensorGraphModel,
    constants: &Constants,
    inputs: &BTreeMap<String, Vec<i64>>,
) -> Result<Evaluation, String> {
    let mut values: BTreeMap<&str, Tensor> = BTreeMap::new();
    for port in &model.inputs {
        let given = inputs
            .get(&port.name)
            .ok_or_else(|| format!("no elements are given for the input {}", port.name))?;
        if Some(given.len()) != tensor_size(&port.shape) {
            return Err(format!(
                "the input {} is given {} elements, and its shape holds {:?}",
                port.name,
                given.len(),
                tensor_size(&port.shape)
            ));
        }
        let domain = domain_of(port);
        if !given
            .iter()
            .enumerate()
            .all(|(offset, &value)| domain.of_element(offset).contains(value))
        {
            return Ok(Evaluation::OutsideDomain(port.name.clone()));
        }
        let tensor = Tensor::new(dtype_of(&port.dtype), &port.shape, given.clone())
            .map_err(|invalid| format!("the input {}: {invalid}", port.name))?;
        values.insert(port.name.as_str(), tensor);
    }
    if let Some(unknown) = inputs
        .keys()
        .find(|name| !model.inputs.iter().any(|port| port.name == **name))
    {
        return Err(format!("{unknown} is no input of the graph"));
    }
    let Some(through) = model.ops.len().checked_sub(1) else {
        return Err("the graph has no operator".to_string());
    };
    let computed = evaluate(model, &constants.by_name(), values, through)
        .map_err(|invalid| invalid.to_string())?;
    model
        .outputs
        .iter()
        .map(|port| {
            computed
                .get(port.name.as_str())
                .map(|tensor| (port.name.clone(), tensor.values().to_vec()))
                .ok_or_else(|| format!("the output {} names no value", port.name))
        })
        .collect::<Result<BTreeMap<_, _>, String>>()
        .map(Evaluation::Outputs)
}

/// The values of the integer type a lane holds an element of `dtype` in:
/// `i4_t` in eight bits and `i48_t` in sixty-four, since no language has an
/// integer type of their width, and every other type in one of its own.
fn held_in(dtype: DType) -> Interval {
    match dtype {
        DType::I4 => Interval {
            least: i64::from(i8::MIN),
            most: i64::from(i8::MAX),
        },
        DType::I48 => Interval {
            least: i64::MIN,
            most: i64::MAX,
        },
        DType::Bool | DType::I8 | DType::I16 | DType::I32 | DType::Shape => {
            Interval::of_type(dtype)
        }
    }
}

/// The interval of each element of the graph input `port` that a generated
/// function holds to its domain at its entry, by its offset, `None` for one
/// whose domain is every value of the type it is held in ([`held_in`]).
fn checked_elements(port: &TensorPort) -> Vec<Option<Interval>> {
    let domain = domain_of(port);
    let held = held_in(dtype_of(&port.dtype));
    (0..tensor_size(&port.shape).unwrap_or(0))
        .map(|offset| {
            let interval = domain.of_element(offset);
            (interval != held).then_some(interval)
        })
        .collect()
}

/// Whether a generated function of `model` checks its inputs at its entry
/// (docs/adr/0177, D7): where an element of an input has a domain narrower
/// than the values of the type it is held in, which its `<sce:requires>`
/// narrows or which an `i4_t` or `i48_t` is of. Such a function reports a
/// refusal for an input outside its domain, and one that checks nothing
/// returns its outputs.
pub fn checks_its_domain(model: &TensorGraphModel) -> bool {
    model
        .inputs
        .iter()
        .any(|port| checked_elements(port).iter().any(Option::is_some))
}

/// The kind of an obligation an operator of a graph carries, as
/// docs/adr/0169, D2 names the kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObligationKind {
    /// docs/adr/0169, D2.1: no condition that makes the graph invalid holds,
    /// an argument its operator's table does not admit, an `ERROR_IF` or a
    /// `LEVEL_CHECK`. Its operator's check in the reference evaluator
    /// discharges it, over its arguments' types, its attributes and its
    /// compile time constants.
    WellFormed,
    /// docs/adr/0169, D2.2: no `REQUIRE` its operator's operation function
    /// states fails for an input of the graph's domain. The reference
    /// evaluator's interval analysis discharges it.
    Total,
}

impl ObligationKind {
    /// The kind's name in docs/adr/0169's manifest.
    pub const fn name(self) -> &'static str {
        match self {
            ObligationKind::WellFormed => "well-formed",
            ObligationKind::Total => "total",
        }
    }

    /// What discharges it where the document is read, as docs/adr/0169's
    /// manifest lists an obligation's dischargers: one, the check inside the
    /// generator that refuses a graph it does not hold for.
    pub const fn dischargers(self) -> &'static [&'static str] {
        match self {
            ObligationKind::WellFormed => &["operator-check"],
            ObligationKind::Total => &["interval-analysis"],
        }
    }
}

/// One obligation of D2 an operator of a graph carries (docs/adr/0177, D2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obligation {
    /// The operator's element, `<sce:op output="y">`.
    pub element: String,
    /// The value the operator defines.
    pub output: String,
    /// The operator's name in the specification.
    pub operator: &'static str,
    pub kind: ObligationKind,
    /// What is to hold, in words.
    pub statement: String,
}

/// The obligations of D2 each operator of `model` carries, in document order
/// (docs/adr/0177, D2; docs/adr/0169, D2 and D5): what a manifest of a set's
/// obligations lists for a tensor graph. [`check`] discharges every one of
/// them or refuses the document, so each obligation of a graph it admits is
/// discharged.
pub fn obligations(model: &TensorGraphModel) -> Vec<Obligation> {
    model
        .ops
        .iter()
        .flat_map(|op| {
            let operator = operator_of(&op.operator);
            let element = format!("<sce:op output=\"{}\">", op.output);
            let well_formed = Obligation {
                element: element.clone(),
                output: op.output.clone(),
                operator: operator.name(),
                kind: ObligationKind::WellFormed,
                statement: format!(
                    "no argument table, ERROR_IF or LEVEL_CHECK condition of {} fails on its \
                     arguments' types, its attributes and its compile time constants",
                    operator.name()
                ),
            };
            let total = states_require(operator).then(|| Obligation {
                element,
                output: op.output.clone(),
                operator: operator.name(),
                kind: ObligationKind::Total,
                statement: format!(
                    "no REQUIRE of {} fails for an input of the graph's domain",
                    operator.name()
                ),
            });
            std::iter::once(well_formed).chain(total)
        })
        .collect()
}

/// Whether the operation function of `operator`, or a helper it calls,
/// states a `REQUIRE`.
const fn states_require(operator: Operator) -> bool {
    match operator {
        Operator::Const
        | Operator::Identity
        | Operator::Reshape
        | Operator::BitwiseAnd
        | Operator::BitwiseOr
        | Operator::BitwiseXor
        | Operator::LogicalAnd
        | Operator::LogicalOr
        | Operator::LogicalXor
        | Operator::Maximum
        | Operator::Minimum
        | Operator::BitwiseNot
        | Operator::Clz
        | Operator::LogicalNot
        | Operator::Select
        | Operator::Equal
        | Operator::Greater
        | Operator::GreaterEqual
        | Operator::ReduceAll
        | Operator::ReduceAny
        | Operator::ReduceMax
        | Operator::ReduceMin
        | Operator::Cast
        | Operator::Reverse
        | Operator::Transpose
        | Operator::ConstShape
        | Operator::Concat
        | Operator::Pad
        | Operator::Slice
        | Operator::Tile
        | Operator::MaxPool2d
        | Operator::Resize => false,
        Operator::Add
        | Operator::Clamp
        | Operator::Matmul
        | Operator::Rescale
        | Operator::Argmax
        | Operator::ArithmeticRightShift
        | Operator::Intdiv
        | Operator::LogicalLeftShift
        | Operator::LogicalRightShift
        | Operator::Mul
        | Operator::Sub
        | Operator::Abs
        | Operator::Negate
        | Operator::ReduceSum
        | Operator::Table
        | Operator::Gather
        | Operator::Scatter
        | Operator::AvgPool2d
        | Operator::Conv2d
        | Operator::Conv3d
        | Operator::DepthwiseConv2d
        | Operator::TransposeConv2d => true,
    }
}

/// Each operator of `model` in document order, against the types of the
/// values above it and the constants the CONSTs above it hold; then the
/// bounds of the value it defines, over the graph's domain, from the bounds
/// of the values it reads, each `REQUIRE` of it held to them (docs/adr/0177,
/// D2).
fn check_graph<'a>(
    model: &'a TensorGraphModel,
    base_dir: &Path,
    document: &str,
) -> Result<BTreeMap<&'a str, Tensor>, Located<ForgeError>> {
    let mut types: BTreeMap<&str, TensorType<'_>> = model
        .inputs
        .iter()
        .map(|port| (port.name.as_str(), port_type(port)))
        .collect();
    let mut bounded: BTreeMap<&str, Bounds> = model
        .inputs
        .iter()
        .map(|port| (port.name.as_str(), domain_of(port)))
        .collect();
    let mut constants: BTreeMap<&str, Tensor> = BTreeMap::new();
    for (through, op) in model.ops.iter().enumerate() {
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
        let input = |name: &str| types[value_named(op, name)];
        let operator = operator_of(&op.operator);
        let checked = match operator {
            Operator::Const => {
                let tensor = constant_of(op, &element, base_dir).map_err(at)?;
                let checked = check_constant(tensor.tensor_type(), output);
                constants.insert(op.output.as_str(), tensor);
                checked
            }
            Operator::ConstShape => {
                let tensor = constant_of(op, &element, base_dir).map_err(at)?;
                let checked = check_const_shape(tensor.tensor_type(), output);
                constants.insert(op.output.as_str(), tensor);
                checked
            }
            Operator::Slice => check_slice(
                input("input1"),
                constant(op, &constants, "start"),
                constant(op, &constants, "size"),
                output,
            ),
            Operator::Pad => check_pad(
                input("input1"),
                constant(op, &constants, "padding"),
                constant(op, &constants, "pad_const"),
                output,
            ),
            Operator::Tile => check_tile(
                input("input1"),
                constant(op, &constants, "multiples"),
                output,
            ),
            Operator::Concat => {
                let inputs: Vec<TensorType<'_>> =
                    values_named(op, "input1").map(|name| types[name]).collect();
                check_concat(&inputs, axis(op), output)
            }
            Operator::Gather => check_gather(
                input("values"),
                input("indices"),
                optional_constant(op, &constants, "row_count"),
                output,
            ),
            Operator::Scatter => check_scatter(
                input("values_in"),
                input("indices"),
                input("input"),
                optional_constant(op, &constants, "row_count"),
                output,
            ),
            Operator::AvgPool2d => check_avg_pool2d(
                input("input"),
                constant(op, &constants, "input_zp"),
                constant(op, &constants, "output_zp"),
                PoolWindow::of(op).window(),
                output,
            ),
            Operator::MaxPool2d => {
                check_max_pool2d(input("input"), PoolWindow::of(op).window(), output)
            }
            Operator::Resize => check_resize(
                input("input"),
                constant(op, &constants, "scale"),
                constant(op, &constants, "offset"),
                constant(op, &constants, "border"),
                resize_mode_of(op),
                output,
            ),
            Operator::Conv2d
            | Operator::Conv3d
            | Operator::DepthwiseConv2d
            | Operator::TransposeConv2d => check_convolution(
                operator,
                input("input"),
                input("weight"),
                input("bias"),
                constant(op, &constants, "input_zp"),
                constant(op, &constants, "weight_zp"),
                ConvWindow::of(op, operator).convolve(),
                output,
            ),
            Operator::Identity => check_identity(input("input1"), output),
            Operator::Reshape => check_reshape(input("input1"), output),
            Operator::Clamp => check_clamp(
                input("input"),
                output,
                integer(op, "min_val"),
                integer(op, "max_val"),
            ),
            Operator::Matmul => check_matmul(
                input("A"),
                input("B"),
                constant(op, &constants, "A_zp"),
                constant(op, &constants, "B_zp"),
                output,
            ),
            Operator::Rescale => {
                check_rescale(input("input"), output, &rescale_arguments(op, &constants))
            }
            Operator::Argmax => check_argmax(input("input"), axis(op), output),
            Operator::Cast => check_cast(input("input"), boolean(op, "input_unsigned"), output),
            Operator::Reverse => check_reverse(input("input1"), axis(op), output),
            Operator::Transpose => check_transpose(input("input1"), &perms(op), output),
            Operator::Table => {
                check_table(input("input1"), constant(op, &constants, "table"), output)
            }
            reduction @ (Operator::ReduceAll
            | Operator::ReduceAny
            | Operator::ReduceMax
            | Operator::ReduceMin
            | Operator::ReduceSum) => {
                check_reduce(reduction_of(reduction), input("input"), axis(op), output)
            }
            elementwise => {
                let inputs: Vec<TensorType<'_>> = input_names(elementwise).map(input).collect();
                check_elementwise(
                    &elementwise_of(op, elementwise, &constants),
                    &inputs,
                    output,
                )
            }
        };
        checked.map_err(&refused)?;
        types.insert(op.output.as_str(), output);
        match bounds_of(op, operator, &bounded, &constants) {
            Ok(found) => {
                bounded.insert(op.output.as_str(), found);
            }
            Err(invalid) if invalid.is_unpredictable() => {
                return Err(at(ValidationError::TensorGraphUnpredictableReachable {
                    element,
                    condition: invalid.to_string(),
                    witness: witness(model, &constants, through),
                }
                .into()));
            }
            Err(invalid) => return Err(refused(invalid)),
        }
    }
    Ok(constants)
}

/// The bounds of the value `op` defines, over every input of the graph's
/// domain, from the bounds of the values it reads; the `REQUIRE` they do not
/// show to hold, where there is one (docs/adr/0177, D2).
fn bounds_of(
    op: &TensorOp,
    operator: Operator,
    bounded: &BTreeMap<&str, Bounds>,
    constants: &BTreeMap<&str, Tensor>,
) -> Result<Bounds, Invalid> {
    let input = |name: &str| &bounded[value_named(op, name)];
    match operator {
        Operator::Const | Operator::ConstShape => {
            Ok(Bounds::of_tensor(&constants[op.output.as_str()]))
        }
        Operator::Slice => bounds::slice(
            input("input1"),
            constant(op, constants, "start"),
            constant(op, constants, "size"),
            &op.shape,
        ),
        Operator::Pad => bounds::pad(
            input("input1"),
            constant(op, constants, "padding"),
            constant(op, constants, "pad_const"),
            &op.shape,
        ),
        Operator::Tile => bounds::tile(
            input("input1"),
            constant(op, constants, "multiples"),
            &op.shape,
        ),
        Operator::Concat => {
            let inputs: Vec<&Bounds> = values_named(op, "input1")
                .map(|name| &bounded[name])
                .collect();
            bounds::concat(&inputs, axis(op), &op.shape)
        }
        Operator::Gather => bounds::gather(
            input("values"),
            input("indices"),
            optional_constant(op, constants, "row_count"),
            &op.shape,
        ),
        Operator::Scatter => bounds::scatter(
            input("values_in"),
            input("indices"),
            input("input"),
            optional_constant(op, constants, "row_count"),
        ),
        Operator::AvgPool2d => bounds::avg_pool2d(
            input("input"),
            constant(op, constants, "input_zp"),
            constant(op, constants, "output_zp"),
            PoolWindow::of(op).window(),
            &op.shape,
        ),
        Operator::MaxPool2d => {
            bounds::max_pool2d(input("input"), PoolWindow::of(op).window(), &op.shape)
        }
        Operator::Resize => bounds::resize(
            input("input"),
            constant(op, constants, "scale"),
            constant(op, constants, "offset"),
            constant(op, constants, "border"),
            resize_mode_of(op),
            &op.shape,
        ),
        Operator::Conv2d
        | Operator::Conv3d
        | Operator::DepthwiseConv2d
        | Operator::TransposeConv2d => bounds::convolution(
            operator,
            input("input"),
            input("weight"),
            input("bias"),
            constant(op, constants, "input_zp"),
            constant(op, constants, "weight_zp"),
            ConvWindow::of(op, operator).convolve(),
            &op.shape,
        ),
        Operator::Identity => Ok(bounds::identity(input("input1"))),
        Operator::Reshape => bounds::reshape(input("input1"), &op.shape),
        Operator::Clamp => bounds::clamp(
            input("input"),
            integer(op, "min_val"),
            integer(op, "max_val"),
        ),
        Operator::Matmul => bounds::matmul(
            input("A"),
            input("B"),
            constant(op, constants, "A_zp"),
            constant(op, constants, "B_zp"),
            &op.shape,
        ),
        Operator::Rescale => bounds::rescale(
            input("input"),
            dtype_of(&op.dtype),
            &rescale_arguments(op, constants),
        ),
        Operator::Argmax => bounds::argmax(input("input"), axis(op), &op.shape),
        Operator::Cast => bounds::cast(
            input("input"),
            dtype_of(&op.dtype),
            boolean(op, "input_unsigned"),
        ),
        Operator::Table => bounds::table(input("input1"), constant(op, constants, "table")),
        Operator::Reverse => bounds::reverse(input("input1"), axis(op)),
        Operator::Transpose => bounds::transpose(input("input1"), &perms(op), &op.shape),
        reduction @ (Operator::ReduceAll
        | Operator::ReduceAny
        | Operator::ReduceMax
        | Operator::ReduceMin
        | Operator::ReduceSum) => {
            bounds::reduce(reduction_of(reduction), input("input"), axis(op), &op.shape)
        }
        elementwise => {
            let inputs: Vec<&Bounds> = input_names(elementwise).map(input).collect();
            bounds::elementwise(
                &elementwise_of(op, elementwise, constants),
                &inputs,
                &op.shape,
            )
        }
    }
}

/// The most elements of the graph's inputs together that a search for a
/// witness evaluates the graph on.
const WITNESS_ELEMENTS: usize = 1 << 20;

/// What each element of a graph input is set to in a search for a witness.
#[derive(Clone, Copy)]
enum Extreme {
    Least,
    Most,
    Zero,
    MinusOne,
}

/// Each [`Extreme`], in the order a search tries them.
const EXTREMES: [Extreme; 4] = [
    Extreme::Least,
    Extreme::Most,
    Extreme::Zero,
    Extreme::MinusOne,
];

impl Extreme {
    /// The `size` elements of an input whose domain is `domain`, each set to
    /// it: the least or the most value its domain gives it, or 0 or -1; `None`
    /// where the domain of an element does not hold 0 or -1 (no value of
    /// `bool_t` is -1).
    fn values(self, domain: &Bounds, size: usize) -> Option<Vec<i64>> {
        (0..size)
            .map(|offset| {
                let interval = domain.of_element(offset);
                let value = match self {
                    Extreme::Least => interval.least,
                    Extreme::Most => interval.most,
                    Extreme::Zero => 0,
                    Extreme::MinusOne => -1,
                };
                interval.contains(value).then_some(value)
            })
            .collect()
    }

    /// How a witness names an input set to it whose elements are not all one
    /// value.
    const fn of_domain(self) -> &'static str {
        match self {
            Extreme::Least => "the least of its domain",
            Extreme::Most => "the most of its domain",
            Extreme::Zero => "0",
            Extreme::MinusOne => "-1",
        }
    }
}

/// An input of the graph on which its operators, up to the one at `through`,
/// reach a `REQUIRE` that fails, written as it is set: each graph input with
/// every element the least value its domain gives it, the most, 0 or -1 (D7),
/// each input set apart where the graph has at most two and all set alike
/// otherwise.
/// `None` where none of these fails, or where the inputs hold more than
/// [`WITNESS_ELEMENTS`] elements together. The interval analysis is sound and
/// not complete, so a refusal with no witness may be of a graph no input
/// fails; it is refused all the same, since its totality is not proved.
fn witness(
    model: &TensorGraphModel,
    constants: &BTreeMap<&str, Tensor>,
    through: usize,
) -> Option<String> {
    let mut elements = 0usize;
    for port in &model.inputs {
        elements = elements.checked_add(tensor_size(&port.shape)?)?;
    }
    if elements > WITNESS_ELEMENTS {
        return None;
    }
    let assignments: Vec<Vec<Extreme>> = if model.inputs.len() <= 2 {
        model
            .inputs
            .iter()
            .fold(vec![Vec::new()], |assignments, _| {
                assignments
                    .into_iter()
                    .flat_map(|prefix| {
                        EXTREMES.into_iter().map(move |extreme| {
                            let mut next = prefix.clone();
                            next.push(extreme);
                            next
                        })
                    })
                    .collect()
            })
    } else {
        EXTREMES
            .into_iter()
            .map(|extreme| vec![extreme; model.inputs.len()])
            .collect()
    };
    'assignment: for assignment in assignments {
        let mut inputs: BTreeMap<&str, Tensor> = BTreeMap::new();
        let mut parts = Vec::new();
        for (port, extreme) in model.inputs.iter().zip(assignment) {
            let size = tensor_size(&port.shape)?;
            let Some(values) = extreme.values(&domain_of(port), size) else {
                continue 'assignment;
            };
            let set = match values.first() {
                Some(&first) if values.iter().all(|&value| value == first) => first.to_string(),
                _ => extreme.of_domain().to_string(),
            };
            let tensor = Tensor::new(dtype_of(&port.dtype), &port.shape, values).ok()?;
            inputs.insert(port.name.as_str(), tensor);
            parts.push(format!("{} at {set}", port.name));
        }
        if matches!(
            evaluate(model, constants, inputs, through),
            Err(invalid) if invalid.is_unpredictable()
        ) {
            return Some(if parts.is_empty() {
                "every input".to_string()
            } else {
                format!("{} in every element", parts.join(" and "))
            });
        }
    }
    None
}

/// Evaluate the operators of `model` up to the one at `through` on the
/// graph inputs `values`, by the reference evaluator: every value they
/// define beside the inputs, or the condition of the first operator that
/// refuses them, where one does.
fn evaluate<'a>(
    model: &'a TensorGraphModel,
    constants: &BTreeMap<&str, Tensor>,
    mut values: BTreeMap<&'a str, Tensor>,
    through: usize,
) -> Result<BTreeMap<&'a str, Tensor>, Invalid> {
    for op in &model.ops[..=through] {
        let value = |name: &str| &values[value_named(op, name)];
        let computed = match operator_of(&op.operator) {
            Operator::Const | Operator::ConstShape => constants[op.output.as_str()].clone(),
            Operator::Slice => {
                reference::slice(value("input1"), value("start"), value("size"), &op.shape)?
            }
            Operator::Pad => reference::pad(
                value("input1"),
                value("padding"),
                value("pad_const"),
                &op.shape,
            )?,
            Operator::Tile => reference::tile(value("input1"), value("multiples"), &op.shape)?,
            Operator::Concat => {
                let inputs: Vec<&Tensor> = values_named(op, "input1")
                    .map(|name| &values[name])
                    .collect();
                reference::concat(&inputs, axis(op), &op.shape)?
            }
            Operator::Gather => reference::gather(
                value("values"),
                value("indices"),
                op.argument("row_count").map(|_| value("row_count")),
                &op.shape,
            )?,
            Operator::Scatter => reference::scatter(
                value("values_in"),
                value("indices"),
                value("input"),
                op.argument("row_count").map(|_| value("row_count")),
            )?,
            Operator::AvgPool2d => reference::avg_pool2d(
                value("input"),
                value("input_zp"),
                value("output_zp"),
                PoolWindow::of(op).window(),
                &op.shape,
            )?,
            Operator::MaxPool2d => {
                reference::max_pool2d(value("input"), PoolWindow::of(op).window(), &op.shape)?
            }
            Operator::Resize => reference::resize(
                value("input"),
                value("scale"),
                value("offset"),
                value("border"),
                resize_mode_of(op),
                &op.shape,
            )?,
            operator @ (Operator::Conv2d
            | Operator::Conv3d
            | Operator::DepthwiseConv2d
            | Operator::TransposeConv2d) => reference::convolution(
                operator,
                value("input"),
                value("weight"),
                value("bias"),
                value("input_zp"),
                value("weight_zp"),
                ConvWindow::of(op, operator).convolve(),
                &op.shape,
            )?,
            Operator::Identity => reference::identity(value("input1")),
            Operator::Reshape => reference::reshape(value("input1"), &op.shape)?,
            Operator::Clamp => reference::clamp(
                value("input"),
                integer(op, "min_val"),
                integer(op, "max_val"),
            )?,
            Operator::Matmul => reference::matmul(
                value("A"),
                value("B"),
                value("A_zp"),
                value("B_zp"),
                &op.shape,
            )?,
            Operator::Rescale => reference::rescale(
                value("input"),
                dtype_of(&op.dtype),
                &rescale_arguments(op, constants),
            )?,
            Operator::Argmax => reference::argmax(value("input"), axis(op), &op.shape)?,
            Operator::Cast => reference::cast(
                value("input"),
                dtype_of(&op.dtype),
                boolean(op, "input_unsigned"),
            )?,
            Operator::Table => reference::table(value("input1"), value("table"))?,
            Operator::Reverse => reference::reverse(value("input1"), axis(op))?,
            Operator::Transpose => reference::transpose(value("input1"), &perms(op), &op.shape)?,
            reduction @ (Operator::ReduceAll
            | Operator::ReduceAny
            | Operator::ReduceMax
            | Operator::ReduceMin
            | Operator::ReduceSum) => {
                reference::reduce(reduction_of(reduction), value("input"), axis(op), &op.shape)?
            }
            elementwise => {
                let inputs: Vec<&Tensor> = input_names(elementwise).map(value).collect();
                reference::elementwise(
                    &elementwise_of(op, elementwise, constants),
                    &inputs,
                    &op.shape,
                )?
            }
        };
        values.insert(op.output.as_str(), computed);
    }
    Ok(values)
}

/// The type of a graph input or output: its data type and its shape.
fn port_type(port: &TensorPort) -> TensorType<'_> {
    TensorType {
        dtype: dtype_of(&port.dtype),
        shape: &port.shape,
    }
}

/// The bounds of the graph input `port` over its domain (docs/adr/0177, D7):
/// every value of its data type, or what its `<sce:requires>` narrows it to.
fn domain_of(port: &TensorPort) -> Bounds {
    let ty = port_type(port);
    match &port.requires {
        None => Bounds::of_type(ty),
        Some(domain) => Bounds::within(ty, intervals(domain))
            .expect("the parser held the domain to the input's data type and shape"),
    }
}

/// The interval of each element `domain` gives, one for every element where
/// both its bounds are one.
fn intervals(domain: &TensorDomain) -> Vec<Interval> {
    let of = |bounds: &[i64], offset: usize| {
        if bounds.len() == 1 {
            bounds[0]
        } else {
            bounds[offset]
        }
    };
    (0..domain.least.len().max(domain.most.len()))
        .map(|offset| Interval {
            least: of(&domain.least, offset),
            most: of(&domain.most, offset),
        })
        .collect()
}

/// The value the input `name` of `op` reads.
fn value_named<'a>(op: &'a TensorOp, name: &str) -> &'a str {
    match op.argument(name) {
        Some(TensorArgumentValue::Value(value)) => value,
        _ => unreachable!("the parser held {name} of {} to a value", op.operator),
    }
}

/// The values the list of inputs `name` of `op` reads, in order.
fn values_named<'a>(op: &'a TensorOp, name: &str) -> impl Iterator<Item = &'a str> {
    match op.argument(name) {
        Some(TensorArgumentValue::Values(values)) => values.iter().map(String::as_str),
        _ => unreachable!(
            "the parser held {name} of {} to a list of values",
            op.operator
        ),
    }
}

/// The names of the inputs of `operator`, its arguments of role
/// [`Role::Input`], in the order its argument table states them.
fn input_names(operator: Operator) -> impl Iterator<Item = &'static str> {
    operator
        .arguments()
        .iter()
        .filter(|argument| argument.role == Role::Input)
        .map(|argument| argument.name)
}

/// The elementwise operator `operator` is, an operator of no other kind, with
/// the compile time constants (read from `constants`) and the attributes of
/// `op` it reads.
fn elementwise_of<'a>(
    op: &TensorOp,
    operator: Operator,
    constants: &'a BTreeMap<&str, Tensor>,
) -> Elementwise<'a> {
    Elementwise::of(
        operator,
        |name| constant(op, constants, name),
        |name| boolean(op, name),
    )
    .unwrap_or_else(|| {
        unreachable!(
            "{} is matched above as an operator of its own kind",
            operator.name()
        )
    })
}

/// The tensor of the CONST, or of the CONST_SHAPE, the compile time constant
/// `name` of `op` reads.
fn constant<'a>(op: &TensorOp, constants: &'a BTreeMap<&str, Tensor>, name: &str) -> &'a Tensor {
    &constants[value_named(op, name)]
}

/// The tensor of the CONST the optional compile time constant `name` of
/// `op` reads, `None` where the graph leaves it out.
fn optional_constant<'a>(
    op: &TensorOp,
    constants: &'a BTreeMap<&str, Tensor>,
    name: &str,
) -> Option<&'a Tensor> {
    op.argument(name).map(|_| constant(op, constants, name))
}

/// RESCALE's arguments beside its input, its compile time constants read from
/// `constants`.
fn rescale_arguments<'a>(op: &TensorOp, constants: &'a BTreeMap<&str, Tensor>) -> Rescale<'a> {
    Rescale {
        multiplier: constant(op, constants, "multiplier"),
        shift: constant(op, constants, "shift"),
        input_zp: constant(op, constants, "input_zp"),
        output_zp: constant(op, constants, "output_zp"),
        scale32: boolean(op, "scale32"),
        rounding_mode: rounding_of(op),
        per_channel: boolean(op, "per_channel"),
        input_unsigned: boolean(op, "input_unsigned"),
        output_unsigned: boolean(op, "output_unsigned"),
    }
}

/// The `axis` of ARGMAX, of a reduction, of REVERSE or of CONCAT, which the
/// parser held to an `i32_t`.
fn axis(op: &TensorOp) -> i32 {
    i32::try_from(integer(op, "axis")).expect("the parser held axis to an i32_t")
}

/// The reduction `operator` is, which an arm of its kind alone asks for.
fn reduction_of(operator: Operator) -> Reduction {
    Reduction::of(operator).expect("a reduction operator")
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

/// The attribute `name` of `op`, which the parser held to a list of
/// `i32_t`.
fn i32_list(op: &TensorOp, name: &str) -> Vec<i32> {
    match op.argument(name) {
        Some(TensorArgumentValue::Integers(values)) => values
            .iter()
            .map(|&value| i32::try_from(value).expect("the parser held the list to i32_t"))
            .collect(),
        _ => unreachable!("the parser held {name} of {} to a list", op.operator),
    }
}

/// TRANSPOSE's `perms`.
fn perms(op: &TensorOp) -> Vec<i32> {
    i32_list(op, "perms")
}

/// The window of AVG_POOL2D or MAX_POOL2D: its attributes `kernel`,
/// `stride` and `pad`.
struct PoolWindow {
    kernel: Vec<i32>,
    stride: Vec<i32>,
    pad: Vec<i32>,
}

impl PoolWindow {
    fn of(op: &TensorOp) -> PoolWindow {
        PoolWindow {
            kernel: i32_list(op, "kernel"),
            stride: i32_list(op, "stride"),
            pad: i32_list(op, "pad"),
        }
    }

    /// The window as the reference evaluator reads it.
    fn window(&self) -> Window<'_> {
        Window {
            kernel: &self.kernel,
            stride: &self.stride,
            pad: &self.pad,
        }
    }
}

/// The window of a convolution: its attributes `pad` (TRANSPOSE_CONV2D's
/// `out_pad`), `stride` and `dilation`, which TRANSPOSE_CONV2D has none
/// of.
struct ConvWindow {
    pad: Vec<i32>,
    stride: Vec<i32>,
    dilation: Vec<i32>,
}

impl ConvWindow {
    fn of(op: &TensorOp, operator: Operator) -> ConvWindow {
        let transposed = operator == Operator::TransposeConv2d;
        ConvWindow {
            pad: i32_list(op, if transposed { "out_pad" } else { "pad" }),
            stride: i32_list(op, "stride"),
            dilation: if transposed {
                Vec::new()
            } else {
                i32_list(op, "dilation")
            },
        }
    }

    /// The window as the reference evaluator reads it.
    fn convolve(&self) -> Convolve<'_> {
        Convolve {
            pad: &self.pad,
            stride: &self.stride,
            dilation: &self.dilation,
        }
    }
}

/// The `bool_t` attribute `name` of `op`.
fn boolean(op: &TensorOp, name: &str) -> bool {
    match op.argument(name) {
        Some(TensorArgumentValue::Bool(value)) => *value,
        _ => unreachable!("the parser held {name} of {} to a bool_t", op.operator),
    }
}

/// RESIZE's mode.
fn resize_mode_of(op: &TensorOp) -> ResizeMode {
    match op.argument("mode") {
        Some(TensorArgumentValue::ResizeMode(name)) => match admission::resize_mode(name) {
            Admission::Admitted(mode) => mode,
            _ => unreachable!("the parser admitted the resize mode {name}"),
        },
        _ => unreachable!("the parser held RESIZE's mode"),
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
