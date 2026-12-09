// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Rust lane of a tensor graph (docs/adr/0177, D9 and the order of work,
//! step 6): the function the graph is, printed as straight-line code over one
//! array per value, each operator computed as its operation function in TOSA
//! 1.1.0 computes it.
//!
//! Every value is an array of its elements in row-major order, of the integer
//! type a lane holds its data type in ([`super::held_in`]): `bool` for
//! `bool_t`, `i8` for `i4_t` and `i8_t`, `i16`, `i32`, and `i64` for
//! `i48_t`. A graph input is a reference to its array, a CONST a `static`,
//! and every other value a local built element by element from the offset of
//! the element (`::core::array::from_fn`), each argument read at the offset
//! its operator reads it at, written out from the shapes.
//!
//! [`super::check`] proved that no `REQUIRE` of an operator fails on an input
//! of the graph's domain, so each operator is printed as what it computes
//! where none fails: a sum, a difference, a product and a scale each written
//! in a type it cannot leave there, and a clip. An operator whose result reads
//! no element of its arguments (a value of no element, an empty inner
//! dimension of MATMUL or axis of ARGMAX, a RESCALE whose every multiplier is
//! 0) is printed as its constant, and a value no graph output reads is not
//! printed.
//!
//! Where an element of an input has a domain narrower than the values of the
//! type it is held in (D7, [`super::checks_its_domain`]), the function checks
//! its inputs at its entry and returns the forge runtime's
//! `AlgorithmError::Precondition`, the failure an algorithm reports for an
//! input outside its domain (`SCE_FORGE.md` §3.4.1), and its outputs otherwise.

use std::collections::{BTreeMap, BTreeSet};

use sce_tensor_graph_reference::bounds::Interval;
use sce_tensor_graph_reference::{tensor_size, DType, Operator, RoundingMode, Tensor};

use super::{
    axis, boolean, checked_elements, checks_its_domain, dtype_of, held_in, integer, operator_of,
    rounding_of, value_named, Constants,
};
use crate::filters;
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::generator::{rust_local_spelling, ImportContext, LangCtx};
use crate::forge::model::{TensorGraphModel, TensorOp, TensorPort};
use crate::generator::Language;
use crate::rust_derive_policy::RustDeriveCategory;

/// The most parameters a function takes before clippy asks for fewer, which
/// a graph of more inputs is let past: its inputs are its signature.
const MOST_ARGUMENTS: usize = 7;

/// The unit of the tensor graph `model`, from the constants `options`
/// carries ([`crate::ForgeCompileOptions::tensor_graph`]).
pub(crate) fn render(
    env: &minijinja::Environment,
    model: &TensorGraphModel,
    imports: &[ImportContext],
    options: &crate::ForgeCompileOptions,
) -> Result<String, ForgeError> {
    let refused = |why: String| -> ForgeError {
        GenerateError::unsupported_at(
            format!("tensor-graph '{}': {why}", model.name),
            model.source_location.clone(),
        )
        .into()
    };
    let Some(constants) = options
        .tensor_graph
        .as_ref()
        .filter(|constants| constants.graph() == model.name)
    else {
        return Err(refused(
            "its constants are built where its document's directory is known, and this \
             route compiles the document's text alone"
                .to_string(),
        ));
    };
    let unit = Unit::lower(model, constants).map_err(&refused)?;
    let lang = LangCtx::new(Language::Rust, imports);
    let mut ctx = lang.base_context(&model.name);
    unit.fill(&mut ctx);
    ctx.insert(
        "outputs_derives_attr".into(),
        RustDeriveCategory::TensorGraphOutputs.derives_attr().into(),
    );
    lang.render(env, "tensor_graph", ctx)
}

/// The function the Rust lane prints for a tensor graph, as a caller names
/// it: what the numerical harness calls it by (docs/adr/0177, D9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    /// The function, in the graph's unit.
    pub function: String,
    /// Whether it checks its inputs at its entry, so returns a `Result`.
    pub fails: bool,
    /// Each graph input, in the order of the parameters.
    pub inputs: Vec<Port>,
    /// Each graph output, in the order of the fields of the outputs.
    pub outputs: Vec<Port>,
}

/// A graph input or output as the Rust lane spells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    /// Its name in the document.
    pub name: String,
    /// The parameter or the field it is.
    pub ident: String,
    /// The type of its elements.
    pub element: &'static str,
}

/// The function the Rust lane prints for `model`, or why it refuses to print
/// one.
pub fn signature(model: &TensorGraphModel) -> Result<Signature, String> {
    let names = Names::of(model)?;
    let port = |port: &TensorPort, ident: &str| Port {
        name: port.name.clone(),
        ident: ident.to_string(),
        element: element_type(dtype_of(&port.dtype)),
    };
    Ok(Signature {
        function: names.function.clone(),
        fails: checks_its_domain(model),
        inputs: model
            .inputs
            .iter()
            .map(|input| port(input, &names.locals[&input.name]))
            .collect(),
        outputs: model
            .outputs
            .iter()
            .map(|output| port(output, &names.fields[&output.name]))
            .collect(),
    })
}

/// The Rust type an element of `dtype` is held in ([`super::held_in`]).
fn element_type(dtype: DType) -> &'static str {
    match dtype {
        DType::Bool => "bool",
        DType::I4 | DType::I8 => "i8",
        DType::I16 => "i16",
        DType::I32 => "i32",
        DType::I48 => "i64",
    }
}

/// The names a unit writes in one scope, each held apart from the others and
/// from the words Rust reserves.
#[derive(Clone, Default)]
struct Scope {
    taken: BTreeMap<String, String>,
}

impl Scope {
    /// Take `spelled` for `what`.
    fn take(&mut self, spelled: &str, what: String) -> Result<(), String> {
        if crate::reader_names::is_reserved_word(Language::Rust, spelled) {
            return Err(format!(
                "{what} is `{spelled}` in Rust, a word Rust reserves"
            ));
        }
        if let Some(first) = self.taken.get(spelled) {
            return Err(format!("{first} and {what} are both `{spelled}` in Rust"));
        }
        self.taken.insert(spelled.to_string(), what);
        Ok(())
    }
}

/// The names the unit of a graph writes, each the spelling of a name of the
/// document.
struct Names {
    /// The function the graph is.
    function: String,
    /// The parameter or the local of each value that no CONST defines, by its
    /// name.
    locals: BTreeMap<String, String>,
    /// The static of each CONST, by the value it defines.
    statics: BTreeMap<String, String>,
    /// The statics of the least and the most value of each element of a graph
    /// input whose elements' domains differ, by its name.
    bounds: BTreeMap<String, (String, String)>,
    /// The field of each graph output, by its name.
    fields: BTreeMap<String, String>,
}

impl Names {
    /// The names of `model`'s unit, or why two names of the document are one
    /// name in Rust, or a name is a word Rust reserves. The function and the
    /// statics share the unit's scope; a parameter or a local may not hide a
    /// static the function reads; a field is of the outputs' own scope.
    fn of(model: &TensorGraphModel) -> Result<Names, String> {
        let function = filters::to_snake_case(model.name.clone());
        let mut module = Scope::default();
        module.take(
            &function,
            format!("the function of the graph {}", model.name),
        )?;
        let mut statics = BTreeMap::new();
        for op in &model.ops {
            if operator_of(&op.operator) == Operator::Const {
                let spelled = static_spelling(&op.output);
                module.take(&spelled, format!("the CONST {}", op.output))?;
                statics.insert(op.output.clone(), spelled);
            }
        }
        let mut bounds = BTreeMap::new();
        for port in &model.inputs {
            let elements = checked_elements(port);
            if elements.iter().any(Option::is_some) && uniform(&elements).is_none() {
                let upper = filters::to_upper_snake_case(port.name.clone());
                let (least, most) = (format!("SCE_LEAST_{upper}"), format!("SCE_MOST_{upper}"));
                module.take(
                    &least,
                    format!("the least of each element of {}", port.name),
                )?;
                module.take(&most, format!("the most of each element of {}", port.name))?;
                bounds.insert(port.name.clone(), (least, most));
            }
        }
        let mut body = module.clone();
        body.taken.remove(&function);
        let mut locals = BTreeMap::new();
        let defined = model.ops.iter().filter_map(|op| {
            (operator_of(&op.operator) != Operator::Const).then_some(op.output.as_str())
        });
        for name in model
            .inputs
            .iter()
            .map(|port| port.name.as_str())
            .chain(defined)
        {
            let spelled = rust_local_spelling(name);
            body.take(&spelled, format!("the value {name}"))?;
            locals.insert(name.to_string(), spelled);
        }
        let mut outputs = Scope::default();
        let mut fields = BTreeMap::new();
        for port in &model.outputs {
            let spelled = rust_local_spelling(&port.name);
            outputs.take(&spelled, format!("the output {}", port.name))?;
            fields.insert(port.name.clone(), spelled);
        }
        Ok(Names {
            function,
            locals,
            statics,
            bounds,
            fields,
        })
    }
}

/// The static of the CONST that defines `name`: its name in upper snake case,
/// held apart from the statics the unit names itself, which begin `SCE_`.
fn static_spelling(name: &str) -> String {
    let upper = filters::to_upper_snake_case(name.to_string());
    if upper.trim_end_matches('_').starts_with("SCE_") {
        format!("{upper}_")
    } else {
        upper
    }
}

/// The one interval every element of an input is checked to, where there is
/// one.
fn uniform(elements: &[Option<Interval>]) -> Option<Interval> {
    let first = (*elements.first()?)?;
    elements
        .iter()
        .all(|element| *element == Some(first))
        .then_some(first)
}

/// The literal of the element `value` of `dtype`, in the type it is held in.
fn literal(dtype: DType, value: i64) -> String {
    match dtype {
        DType::Bool => (value != 0).to_string(),
        DType::I48 if value == i64::MIN => "i64::MIN".to_string(),
        DType::I4 | DType::I8 | DType::I16 | DType::I32 | DType::I48 => value.to_string(),
    }
}

/// `expression` less `value`, written without a difference of 0.
fn minus(expression: String, value: i64) -> String {
    match value {
        0 => expression,
        value if value > 0 => format!("{expression} - {value}"),
        value => format!("{expression} + {}", value.unsigned_abs()),
    }
}

/// `expression` and `value`, written without a sum of 0.
fn plus(expression: &str, value: i64) -> String {
    match value {
        0 => expression.to_string(),
        value if value > 0 => format!("{expression} + {value}"),
        value => format!("{expression} - {}", value.unsigned_abs()),
    }
}

/// The low `width` bits of `value` read unsigned (`zero_extend`).
fn zero_extend(value: i64, width: u32) -> i64 {
    value & ((1i64 << width) - 1)
}

/// The low `width` bits of `value` read signed (`static_cast` to a narrower
/// type).
fn truncate(value: i64, width: u32) -> i64 {
    let above = 64 - width;
    (value << above) >> above
}

/// The stride of each dimension of `shape` in row-major order.
fn strides(shape: &[usize]) -> Vec<usize> {
    let mut strides: Vec<usize> = shape
        .iter()
        .rev()
        .scan(1usize, |next, &extent| {
            let stride = *next;
            *next = next.saturating_mul(extent);
            Some(stride)
        })
        .collect();
    strides.reverse();
    strides
}

/// The number of elements of a value of `shape`.
fn size_of(shape: &[usize]) -> Result<usize, String> {
    tensor_size(shape).ok_or_else(|| format!("a value of shape {shape:?} has too many elements"))
}

/// One dimension of the value an operator computes, as an argument is read
/// along it: its stride in the value, its extent, and the stride the
/// argument's offset steps by along it, 0 where the argument is broadcast
/// along it or does not have it.
struct Dimension {
    stride: usize,
    extent: usize,
    step: usize,
}

/// The offset an argument is read at for the element of the value at
/// `sce_o`, and whether it reads `sce_o`.
struct Offset {
    text: String,
    reads_offset: bool,
}

/// The offset of the element of an argument that the element at `sce_o` of
/// a value of `size` elements reads, along `dimensions`, and along each of
/// `terms`, a variable of a loop of the operator with the stride it steps
/// by. A dimension of extent 1 or of step 0 is left out, and two the argument
/// holds in the order the value holds them are read as one, so an argument
/// of the value's own shape is read at `sce_o`.
fn offset(size: usize, dimensions: Vec<Dimension>, terms: &[(&str, usize)]) -> Offset {
    let mut kept: Vec<Dimension> = dimensions
        .into_iter()
        .filter(|dimension| dimension.extent > 1 && dimension.step > 0)
        .collect();
    kept.sort_by_key(|dimension| dimension.stride);
    let mut merged: Vec<Dimension> = Vec::new();
    for dimension in kept {
        match merged.last_mut() {
            Some(inner)
                if dimension.stride == inner.stride * inner.extent
                    && dimension.step == inner.step * inner.extent =>
            {
                inner.extent *= dimension.extent;
            }
            _ => merged.push(dimension),
        }
    }
    let mut parts = Vec::new();
    for dimension in merged.iter().rev() {
        let mut part = "sce_o".to_string();
        if dimension.stride != 1 {
            part = format!("{part} / {}", dimension.stride);
        }
        if dimension.stride * dimension.extent < size {
            part = format!("{part} % {}", dimension.extent);
        }
        if dimension.step != 1 {
            part = format!("{part} * {}", dimension.step);
        }
        parts.push(part);
    }
    let reads_offset = !parts.is_empty();
    for &(variable, step) in terms {
        match step {
            0 => {}
            1 => parts.push(variable.to_string()),
            step => parts.push(format!("{variable} * {step}")),
        }
    }
    Offset {
        text: if parts.is_empty() {
            "0".to_string()
        } else {
            parts.join(" + ")
        },
        reads_offset,
    }
}

/// The offset of an argument of the value's own shape.
fn same(shape: &[usize], size: usize) -> Offset {
    offset(
        size,
        shape
            .iter()
            .zip(strides(shape))
            .map(|(&extent, stride)| Dimension {
                stride,
                extent,
                step: stride,
            })
            .collect(),
        &[],
    )
}

/// The offset of an argument of `shape` broadcast to the value's shape
/// `out`, of the same rank (`apply_broadcast`).
fn broadcast(out: &[usize], shape: &[usize], size: usize) -> Offset {
    offset(
        size,
        out.iter()
            .zip(strides(out))
            .zip(shape.iter().zip(strides(shape)))
            .map(|((&extent, stride), (&argument, step))| Dimension {
                stride,
                extent,
                step: if argument == extent { step } else { 0 },
            })
            .collect(),
        &[],
    )
}

/// The step along the batch dimension `at` of MATMUL's output `out` of the
/// operand of `shape`, whose batch dimensions are right-aligned in the
/// output's (`right_align_matmul_batch_shape`), and 0 where it has none there
/// or is broadcast along it.
fn batch_step(out: &[usize], shape: &[usize], at: usize) -> usize {
    let (batches, own) = (out.len() - 2, shape.len() - 2);
    let lead = batches - own;
    if at < lead || shape[at - lead] != out[at] {
        0
    } else {
        strides(shape)[at - lead]
    }
}

/// Where the unit holds a value of the graph.
enum Held {
    /// A graph input, a parameter.
    Parameter(String),
    /// The output of a CONST, a static.
    Static(String),
    /// The output of any other operator, a local.
    Local(String),
}

/// A value of the graph as the unit holds it.
struct Value<'a> {
    dtype: DType,
    shape: &'a [usize],
    held: Held,
}

impl Value<'_> {
    /// The name the unit holds it by.
    fn ident(&self) -> &str {
        match &self.held {
            Held::Parameter(ident) | Held::Static(ident) | Held::Local(ident) => ident,
        }
    }

    /// Its element at `offset`.
    fn element(&self, offset: &Offset) -> String {
        format!("{}[{}]", self.ident(), offset.text)
    }

    /// A copy of its array.
    fn whole(&self) -> String {
        match &self.held {
            Held::Parameter(ident) => format!("*{ident}"),
            Held::Static(ident) | Held::Local(ident) => ident.clone(),
        }
    }
}

/// An operator as the unit computes it: the expression of its output's array
/// and the values it reads.
struct Lowered<'m> {
    value: String,
    reads: BTreeSet<&'m str>,
}

impl<'m> Lowered<'m> {
    /// A value that reads no element of an argument.
    fn constant(value: String) -> Lowered<'m> {
        Lowered {
            value,
            reads: BTreeSet::new(),
        }
    }

    /// The value whose element at `sce_o` is `body`, which reads `sce_o`
    /// where `reads_offset` says so, and the values `reads`.
    fn elementwise(body: String, reads_offset: bool, reads: &[&'m str]) -> Lowered<'m> {
        let parameter = if reads_offset { "sce_o" } else { "_" };
        Lowered {
            value: format!("::core::array::from_fn(|{parameter}| {body})"),
            reads: reads.iter().copied().collect(),
        }
    }
}

/// The tensor the CONST that defines `value`, an argument of `op` or `op`
/// itself, holds.
fn constant_of<'c>(
    constants: &'c Constants,
    op: &TensorOp,
    value: &str,
) -> Result<&'c Tensor, String> {
    constants.of(value).ok_or_else(|| {
        format!(
            "the value {value} <sce:op output=\"{}\"> reads is no CONST the check built",
            op.output
        )
    })
}

/// The one value of the compile time constant `name` of `op`.
fn scalar(constants: &Constants, op: &TensorOp, name: &str) -> Result<i64, String> {
    constant_of(constants, op, value_named(op, name))?
        .values()
        .first()
        .copied()
        .ok_or_else(|| format!("{name} of <sce:op output=\"{}\"> has no value", op.output))
}

/// Each value of a graph as the unit holds it, by its name.
type Values<'m> = BTreeMap<&'m str, Value<'m>>;

/// The value the input `name` of `op` reads, by its name.
fn argument<'m, 'v>(
    op: &'m TensorOp,
    values: &'v Values<'m>,
    name: &str,
) -> (&'m str, &'v Value<'m>) {
    let value = value_named(op, name);
    (value, &values[value])
}

/// The array of the value `op`, an operator other than CONST, computes, from
/// the values of the graph as the unit holds them.
fn lower<'m>(
    op: &'m TensorOp,
    operator: Operator,
    values: &Values<'m>,
    constants: &Constants,
) -> Result<Lowered<'m>, String> {
    let size = size_of(&op.shape)?;
    if size == 0 {
        return Ok(Lowered::constant("[]".to_string()));
    }
    let shape = op.shape.as_slice();
    let named = |name: &str| argument(op, values, name);
    match operator {
        Operator::Const => Err("a CONST is a static, not a step".to_string()),
        Operator::Identity | Operator::Reshape => {
            let (read, input) = named("input1");
            Ok(Lowered {
                value: input.whole(),
                reads: BTreeSet::from([read]),
            })
        }
        Operator::Add => {
            let ((first, input1), (second, input2)) = (named("input1"), named("input2"));
            let (offset1, offset2) = (
                broadcast(shape, input1.shape, size),
                broadcast(shape, input2.shape, size),
            );
            Ok(Lowered::elementwise(
                format!(
                    "{} + {}",
                    input1.element(&offset1),
                    input2.element(&offset2)
                ),
                offset1.reads_offset || offset2.reads_offset,
                &[first, second],
            ))
        }
        Operator::Clamp => {
            let (read, input) = named("input");
            let at = same(shape, size);
            Ok(Lowered::elementwise(
                format!(
                    "{}.clamp({}, {})",
                    input.element(&at),
                    integer(op, "min_val"),
                    integer(op, "max_val")
                ),
                at.reads_offset,
                &[read],
            ))
        }
        Operator::Matmul => matmul(op, named("A"), named("B"), size, constants),
        Operator::Rescale => rescale(op, named("input"), size, constants),
        Operator::Argmax => {
            let (read, input) = named("input");
            let along = usize::try_from(axis(op))
                .map_err(|_| "ARGMAX's axis is no dimension of its input".to_string())?;
            let length = input.shape[along];
            if length == 0 {
                return Ok(Lowered::constant(format!("[0; {size}]")));
            }
            let least = match input.dtype {
                DType::I8 => "i8::MIN",
                DType::I16 => "i16::MIN",
                other => return Err(format!("ARGMAX reads no {}", other.name())),
            };
            let input_strides = strides(input.shape);
            let at = offset(
                size,
                shape
                    .iter()
                    .zip(strides(shape))
                    .enumerate()
                    .map(|(dimension, (&extent, stride))| Dimension {
                        stride,
                        extent,
                        step: input_strides[if dimension < along {
                            dimension
                        } else {
                            dimension + 1
                        }],
                    })
                    .collect(),
                &[("sce_i", input_strides[along])],
            );
            // The first greatest element: one replaces the index only where it
            // is above every element before it, from the least of the type.
            Ok(Lowered::elementwise(
                format!(
                    "(0..{length})\n            .fold((0, {least}), |(sce_at, sce_most), sce_i| {{\n                let sce_value = {};\n                if sce_value > sce_most {{\n                    (sce_i, sce_value)\n                }} else {{\n                    (sce_at, sce_most)\n                }}\n            }})\n            .0 as i32",
                    input.element(&at)
                ),
                at.reads_offset,
                &[read],
            ))
        }
    }
}

/// MATMUL: each element of the output the sum over the inner dimension of
/// the products of `A`'s and `B`'s elements less their zero points, in the
/// accumulator's type, `i32` for `i8_t` and `i64` for `i16_t` (whose
/// `i48_t` every partial sum is proved to stay in).
fn matmul<'m>(
    op: &TensorOp,
    (first, a): (&'m str, &Value<'m>),
    (second, b): (&'m str, &Value<'m>),
    size: usize,
    constants: &Constants,
) -> Result<Lowered<'m>, String> {
    let accumulator = match a.dtype {
        DType::I8 => "i32",
        DType::I16 => "i64",
        other => return Err(format!("MATMUL reads no {}", other.name())),
    };
    let shape = op.shape.as_slice();
    let inner = a.shape[a.shape.len() - 1];
    if inner == 0 {
        return Ok(Lowered::constant(format!("[0; {size}]")));
    }
    let (a_strides, b_strides) = (strides(a.shape), strides(b.shape));
    let rank = shape.len();
    let along = |of: &[usize], height: usize, width: usize| -> Vec<Dimension> {
        shape
            .iter()
            .zip(strides(shape))
            .enumerate()
            .map(|(dimension, (&extent, stride))| Dimension {
                stride,
                extent,
                step: if dimension + 2 < rank {
                    batch_step(shape, of, dimension)
                } else if dimension + 2 == rank {
                    height
                } else {
                    width
                },
            })
            .collect()
    };
    let a_at = offset(
        size,
        along(a.shape, a_strides[a.shape.len() - 2], 0),
        &[("sce_c", a_strides[a.shape.len() - 1])],
    );
    let b_at = offset(
        size,
        along(b.shape, 0, b_strides[b.shape.len() - 1]),
        &[("sce_c", b_strides[b.shape.len() - 2])],
    );
    let operand = |value: &Value<'_>, at: &Offset, zero_point: i64| {
        let widened = format!("{accumulator}::from({})", value.element(at));
        if zero_point == 0 {
            widened
        } else {
            format!("({})", minus(widened, zero_point))
        }
    };
    Ok(Lowered::elementwise(
        format!(
            "(0..{inner})\n            .map(|sce_c| {} * {})\n            .sum::<{accumulator}>()",
            operand(a, &a_at, scalar(constants, op, "A_zp")?),
            operand(b, &b_at, scalar(constants, op, "B_zp")?),
        ),
        a_at.reads_offset || b_at.reads_offset,
        &[first, second],
    ))
}

/// RESCALE's output element for the scaled `result` (`apply_add_s`, then
/// `apply_clip_s`, or `apply_clip_u` and the truncation where the output is
/// read unsigned), computed here where no element is read.
fn rescaled_constant(result: i64, out_t: DType, output_zp: i64, output_unsigned: bool) -> i64 {
    if output_unsigned {
        let result = result + zero_extend(output_zp, out_t.width());
        let most = out_t.maximum_u();
        truncate(
            if zero_extend(result, 32) < most {
                result
            } else {
                most
            },
            out_t.width(),
        )
    } else {
        (result + output_zp).clamp(out_t.minimum_s(), out_t.maximum_s())
    }
}

/// RESCALE: each element less the input's zero point, scaled by its
/// channel's multiplier and shift with its rounding, plus the output's zero
/// point and clipped to the output's type, computed in `i64`, which holds
/// every product of a 32-bit value and multiplier with its rounding.
fn rescale<'m>(
    op: &TensorOp,
    (read, input): (&'m str, &Value<'m>),
    size: usize,
    constants: &Constants,
) -> Result<Lowered<'m>, String> {
    let (in_t, out_t) = (input.dtype, dtype_of(&op.dtype));
    let multiplier = constant_of(constants, op, value_named(op, "multiplier"))?.values();
    let shift = constant_of(constants, op, value_named(op, "shift"))?.values();
    let (input_zp, output_zp) = (
        scalar(constants, op, "input_zp")?,
        scalar(constants, op, "output_zp")?,
    );
    let output_unsigned = boolean(op, "output_unsigned");
    let double_round = boolean(op, "scale32") && rounding_of(op) == RoundingMode::DoubleRound;
    let out_element = element_type(out_t);
    // The rounding of each channel where the value is at least 0, and where
    // it is below: one half of the shift, and with DOUBLE_ROUND past a shift
    // of 31 that and 2^30 more toward the value's sign.
    let (up, down): (Vec<i64>, Vec<i64>) = shift
        .iter()
        .map(|&shift| {
            let half = 1i64 << (shift - 1);
            if double_round && shift > 31 {
                (half + (1 << 30), half - (1 << 30))
            } else {
                (half, half)
            }
        })
        .unzip();
    if multiplier.iter().all(|&multiplier| multiplier == 0) {
        // Every rounding is at least 0 and below 2^shift, so a scale by 0 is 0.
        return Ok(Lowered::constant(format!(
            "[{}; {size}]",
            literal(
                out_t,
                rescaled_constant(0, out_t, output_zp, output_unsigned)
            )
        )));
    }
    let channels = multiplier.len();
    let varies = |of: &[i64]| of.iter().any(|&each| each != of[0]);
    let pick = |of: &[i64]| {
        if varies(of) {
            let each: Vec<String> = of.iter().map(i64::to_string).collect();
            format!("[{}][sce_channel]", each.join(", "))
        } else {
            of[0].to_string()
        }
    };
    let at = same(&op.shape, size);
    let element = input.element(&at);
    let value = if boolean(op, "input_unsigned") {
        let unsigned = match in_t {
            DType::I8 => "u8",
            DType::I16 => "u16",
            other => return Err(format!("RESCALE reads no {} unsigned", other.name())),
        };
        minus(
            format!("i64::from({element} as {unsigned})"),
            zero_extend(input_zp, in_t.width()),
        )
    } else if in_t == DType::I48 {
        minus(element, input_zp)
    } else {
        minus(format!("i64::from({element})"), input_zp)
    };
    let mut lines = vec![format!("let sce_value = {value};")];
    let per_channel = [multiplier, shift, up.as_slice(), down.as_slice()]
        .into_iter()
        .any(varies);
    if per_channel {
        lines.push(if channels == size {
            "let sce_channel = sce_o;".to_string()
        } else {
            format!("let sce_channel = sce_o % {channels};")
        });
    }
    let round = if up != down {
        lines.push(format!(
            "let sce_round = if sce_value >= 0 {{ {} }} else {{ {} }};",
            pick(&up[..]),
            pick(&down[..])
        ));
        "sce_round".to_string()
    } else {
        pick(&up[..])
    };
    let product = if !varies(multiplier) && multiplier[0] == 1 {
        "sce_value".to_string()
    } else {
        format!("sce_value * {}", pick(multiplier))
    };
    lines.push(format!(
        "let sce_result = ({product} + {round}) >> {};",
        pick(shift)
    ));
    let result = if output_unsigned {
        let zero_point = zero_extend(output_zp, out_t.width());
        if zero_point != 0 {
            lines.push(format!("let sce_result = sce_result + {zero_point};"));
        }
        let most = out_t.maximum_u();
        format!(
            "(if (sce_result & 0xFFFF_FFFF) < {most} {{\n                sce_result\n            }} else {{\n                {most}\n            }}) as {out_element}"
        )
    } else {
        let shifted = plus("sce_result", output_zp);
        if out_t == DType::I32 {
            // The sum is proved to be a value of i32_t, so clipping it to
            // i32_t leaves it.
            if output_zp == 0 {
                "sce_result as i32".to_string()
            } else {
                format!("({shifted}) as i32")
            }
        } else {
            let clipped = if output_zp == 0 {
                shifted
            } else {
                format!("({shifted})")
            };
            format!(
                "{clipped}.clamp({}, {}) as {out_element}",
                out_t.minimum_s(),
                out_t.maximum_s()
            )
        }
    };
    lines.push(result);
    Ok(Lowered::elementwise(
        format!(
            "{{\n            {}\n        }}",
            lines.join("\n            ")
        ),
        at.reads_offset || per_channel,
        &[read],
    ))
}

/// The graph's unit, as its template prints it.
struct Unit {
    graph: String,
    function: String,
    fails: bool,
    params: Vec<serde_json::Value>,
    checks: Vec<String>,
    unread: Vec<String>,
    statics: Vec<serde_json::Value>,
    steps: Vec<serde_json::Value>,
    fields: Vec<serde_json::Value>,
}

impl Unit {
    /// The unit of `model`, whose constants are `constants`.
    fn lower(model: &TensorGraphModel, constants: &Constants) -> Result<Unit, String> {
        let names = Names::of(model)?;
        let mut values: Values<'_> = BTreeMap::new();
        for port in &model.inputs {
            values.insert(
                port.name.as_str(),
                Value {
                    dtype: dtype_of(&port.dtype),
                    shape: &port.shape,
                    held: Held::Parameter(names.locals[&port.name].clone()),
                },
            );
        }
        for op in &model.ops {
            let held = match names.statics.get(&op.output) {
                Some(spelled) => Held::Static(spelled.clone()),
                None => Held::Local(names.locals[&op.output].clone()),
            };
            values.insert(
                op.output.as_str(),
                Value {
                    dtype: dtype_of(&op.dtype),
                    shape: &op.shape,
                    held,
                },
            );
        }

        // The entry: each input with an element held to its domain there.
        let mut live: BTreeSet<&str> = model
            .outputs
            .iter()
            .map(|port| port.name.as_str())
            .collect();
        let mut statics = Vec::new();
        let mut checks = Vec::new();
        let mut params = Vec::new();
        for port in &model.inputs {
            let dtype = dtype_of(&port.dtype);
            let ident = &names.locals[&port.name];
            let elements = checked_elements(port);
            let domain = if !elements.iter().any(Option::is_some) {
                None
            } else if let Some(interval) = uniform(&elements) {
                let (least, most) = (
                    literal(dtype, interval.least),
                    literal(dtype, interval.most),
                );
                checks.push(format!(
                    "{ident}.iter().all(|sce_e| ({least}..={most}).contains(sce_e))"
                ));
                Some(format!("each element from {least} to {most}"))
            } else {
                let (least, most) = &names.bounds[&port.name];
                let held = held_in(dtype);
                let ty = format!("[{}; {}]", element_type(dtype), elements.len());
                for (spelled, end) in [(least, "least"), (most, "most")] {
                    let bound = |element: &Option<Interval>| {
                        let interval = element.unwrap_or(held);
                        literal(
                            dtype,
                            if end == "least" {
                                interval.least
                            } else {
                                interval.most
                            },
                        )
                    };
                    statics.push(serde_json::json!({
                        "ident": spelled,
                        "ty": ty,
                        "values": elements.iter().map(bound).collect::<Vec<_>>().join(", "),
                        "doc": format!("The {end} value of each element of the input `{}`.", port.name),
                    }));
                }
                checks.push(format!(
                    "{ident}\n        .iter()\n        .zip(&{least})\n        .zip(&{most})\n        .all(|((sce_e, sce_least), sce_most)| (sce_least..=sce_most).contains(&sce_e))"
                ));
                Some(format!(
                    "each element from its value in `{least}` to its value in `{most}`"
                ))
            };
            if domain.is_some() {
                live.insert(port.name.as_str());
            }
            params.push(serde_json::json!({
                "ident": ident,
                "ty": format!("[{}; {}]", element_type(dtype), size_of(&port.shape)?),
                "name": port.name,
                "dtype": port.dtype,
                "shape": format!("{:?}", port.shape),
                "domain": domain,
            }));
        }

        // Each operator whose value a graph output reads, from the last; a
        // CONST is a static.
        let mut steps = Vec::new();
        let mut held = Vec::new();
        for op in model.ops.iter().rev() {
            if !live.contains(op.output.as_str()) {
                continue;
            }
            let value = &values[op.output.as_str()];
            let ty = format!("[{}; {}]", element_type(value.dtype), size_of(&op.shape)?);
            let operator = operator_of(&op.operator);
            if operator == Operator::Const {
                let tensor = constant_of(constants, op, &op.output)?;
                held.push(serde_json::json!({
                    "ident": value.ident(),
                    "ty": ty,
                    "values": tensor
                        .values()
                        .iter()
                        .map(|&element| literal(value.dtype, element))
                        .collect::<Vec<_>>()
                        .join(", "),
                    "doc": format!("The CONST `{}`.", op.output),
                }));
                continue;
            }
            let lowered = lower(op, operator, &values, constants)?;
            live.extend(lowered.reads.iter().copied());
            steps.push(serde_json::json!({
                "ident": value.ident(),
                "ty": ty,
                "value": lowered.value,
                "operator": operator.name(),
                "name": op.output,
            }));
        }
        steps.reverse();
        statics.extend(held.into_iter().rev());

        let unread = model
            .inputs
            .iter()
            .filter(|port| !live.contains(port.name.as_str()))
            .map(|port| names.locals[&port.name].clone())
            .collect();
        let fields = model
            .outputs
            .iter()
            .map(|port| {
                let ident = &names.fields[&port.name];
                let value = &values[port.name.as_str()];
                let shorthand = matches!(&value.held, Held::Local(local) if local == ident);
                Ok(serde_json::json!({
                    "ident": ident,
                    "ty": format!("[{}; {}]", element_type(value.dtype), size_of(&port.shape)?),
                    "name": port.name,
                    "dtype": port.dtype,
                    "shape": format!("{:?}", port.shape),
                    "value": value.whole(),
                    "shorthand": shorthand,
                }))
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Unit {
            graph: model.name.clone(),
            function: names.function,
            fails: checks_its_domain(model),
            params,
            checks,
            unread,
            statics,
            steps,
            fields,
        })
    }

    /// The unit's part of the template's context.
    fn fill(self, ctx: &mut serde_json::Map<String, serde_json::Value>) {
        ctx.insert(
            "too_many_arguments".into(),
            (self.params.len() > MOST_ARGUMENTS).into(),
        );
        ctx.insert("graph_name".into(), self.graph.into());
        ctx.insert("function".into(), self.function.into());
        ctx.insert("fails".into(), self.fails.into());
        ctx.insert("params".into(), self.params.into());
        ctx.insert("checks".into(), self.checks.into());
        ctx.insert("unread".into(), self.unread.into());
        ctx.insert("statics".into(), self.statics.into());
        ctx.insert("steps".into(), self.steps.into());
        ctx.insert("fields".into(), self.fields.into());
    }
}
