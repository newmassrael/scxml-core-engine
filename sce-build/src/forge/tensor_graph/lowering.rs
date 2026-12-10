// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The lowering of a tensor graph every lane prints (docs/adr/0177, D9 and
//! the order of work, step 6): the function the graph is, as straight-line
//! code over one array per value, each operator computed as its operation
//! function in TOSA 1.1.0 computes it. What the function computes is decided
//! here, once, for every lane: which values are printed, the offset each
//! argument of an operator is read at, each operator's arithmetic with its
//! zero points, its rounding and its clip, and the check of the domain at the
//! entry. A lane's template only spells it ([`Unit`]), and a lane's names are
//! its own spelling of the document's.
//!
//! Every value is an array of its elements in row-major order, of the integer
//! type a lane holds its data type in ([`held`]): `bool` for `bool_t`, `i8`
//! for `i4_t` and `i8_t`, `i16`, `i32`, and `i64` for `i48_t`. A graph input
//! is a parameter, a CONST a constant of the unit, and every other value a
//! local built element by element from the offset of the element, `o`.
//!
//! [`super::check`] proved that no `REQUIRE` of an operator fails on an input
//! of the graph's domain, so each operator is lowered to what it computes
//! where none fails: a sum, a difference, a product and a scale each in a
//! type it cannot leave there, and a clip. An operator whose result reads no
//! element of its arguments (a value of no element, an empty inner dimension
//! of MATMUL or axis of ARGMAX, a RESCALE whose every multiplier is 0) is
//! lowered to its constant, and a value no graph output reads is not printed.
//!
//! Where an element of an input has a domain narrower than the values of the
//! type it is held in (D7, [`super::checks_its_domain`]), the function checks
//! its inputs at its entry and reports the forge runtime's precondition
//! failure, the failure an algorithm reports for an input outside its domain
//! (`SCE_FORGE.md` §3.4.1), and its outputs otherwise.

use std::collections::{BTreeMap, BTreeSet};

use sce_tensor_graph_reference::admission::Role;
use sce_tensor_graph_reference::bounds::Interval;
use sce_tensor_graph_reference::{
    reciprocal_scale, tensor_size, DType, Operator, Reduction, ResizeMode, RoundingMode, Tensor,
};
use serde::Serialize;

use super::{
    axis, boolean, checked_elements, checks_its_domain, dtype_of, held_in, integer, operator_of,
    perms, resize_mode_of, rounding_of, value_named, values_named, Constants, ConvWindow,
    PoolWindow,
};
use crate::filters;
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::generator::{forge_algorithm_symbol, forge_local_id, ImportContext, LangCtx};
use crate::forge::model::{TensorGraphModel, TensorOp, TensorPort};
use crate::generator::Language;
use crate::rust_derive_policy::RustDeriveCategory;

/// The unit of the tensor graph `model` in `language`, from the constants
/// `options` carries ([`crate::ForgeCompileOptions::tensor_graph`]), rendered
/// by the lane's template `tensor_graph`.
pub(crate) fn render(
    env: &minijinja::Environment,
    model: &TensorGraphModel,
    imports: &[ImportContext],
    options: &crate::ForgeCompileOptions,
    language: Language,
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
    let unit = Unit::lower(model, constants, language).map_err(&refused)?;
    let lang = LangCtx::new(language, imports);
    let mut ctx = lang.base_context(&model.name);
    ctx.insert(
        "unit".into(),
        serde_json::to_value(&unit).map_err(|e| refused(e.to_string()))?,
    );
    if language == Language::Rust {
        ctx.insert(
            "outputs_derives_attr".into(),
            RustDeriveCategory::TensorGraphOutputs.derives_attr().into(),
        );
    }
    lang.render(env, "tensor_graph", ctx)
}

/// The function a lane prints for a tensor graph, as a caller names it: what
/// the numerical harness calls it by (docs/adr/0177, D9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    /// The function, in the graph's unit.
    pub function: String,
    /// The type of its outputs, in the graph's unit.
    pub outputs_type: String,
    /// Whether it checks its inputs at its entry, so reports a failure.
    pub fails: bool,
    /// Each graph input, in the order of the parameters.
    pub inputs: Vec<Port>,
    /// Each graph output, in the order of the fields of the outputs.
    pub outputs: Vec<Port>,
}

/// A graph input or output as a lane spells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    /// Its name in the document.
    pub name: String,
    /// The parameter or the field it is.
    pub ident: String,
    /// The integer type its elements are held in ([`held`]).
    pub element: &'static str,
    /// The number of its elements.
    pub size: usize,
}

/// The function `language`'s lane prints for `model`, or why it refuses to
/// print one.
pub fn signature(model: &TensorGraphModel, language: Language) -> Result<Signature, String> {
    let names = Names::of(model, language)?;
    let port = |port: &TensorPort, ident: &str| -> Result<Port, String> {
        Ok(Port {
            name: port.name.clone(),
            ident: ident.to_string(),
            element: held(dtype_of(&port.dtype)),
            size: size_of(&port.shape)?,
        })
    };
    Ok(Signature {
        function: names.function.clone(),
        outputs_type: names.outputs.clone(),
        fails: checks_its_domain(model),
        inputs: model
            .inputs
            .iter()
            .map(|input| port(input, &names.locals[&input.name]))
            .collect::<Result<_, _>>()?,
        outputs: model
            .outputs
            .iter()
            .map(|output| port(output, &names.fields[&output.name]))
            .collect::<Result<_, _>>()?,
    })
}

/// The integer type an element of `dtype` is held in ([`super::held_in`]),
/// named as Rust names it; a lane's template spells it in its own language.
pub fn held(dtype: DType) -> &'static str {
    match dtype {
        DType::Bool => "bool",
        DType::I4 | DType::I8 => "i8",
        DType::I16 => "i16",
        DType::I32 => "i32",
        DType::I48 | DType::Shape => "i64",
    }
}

/// How a lane's diagnostics name the language it prints.
fn language_name(language: Language) -> &'static str {
    match language {
        Language::Rust => "Rust",
        Language::C11 => "C",
        Language::Cpp => "C++",
        Language::Go => "Go",
        Language::Kotlin => "Kotlin",
        Language::Python => "Python",
        Language::Swift => "Swift",
    }
}

/// The names a lane's code calls bare in the body of the function a graph
/// is: Python's `len` and `range`, and Swift's `precondition`. A local of
/// one of those spellings would hide it, and so would the function itself,
/// which shares the unit's scope with them: a Python module's function of that
/// name replaces the builtin for the module, and a Swift enum's static function
/// of that name is what its own body's call finds first. So a local is shifted
/// off them ([`local_spelling`]) and the function is refused where it is one
/// ([`Names::of`]). Every other name a lane's body writes is a type, is written
/// through its package or its namespace, or is a constant of the unit, which no
/// local is spelled as.
fn bare_calls(language: Language) -> &'static [&'static str] {
    match language {
        Language::Python => &["len", "range"],
        Language::Swift => &["precondition"],
        Language::Rust | Language::C11 | Language::Cpp | Language::Go | Language::Kotlin => &[],
    }
}

/// How `language` spells a parameter or a local the document names `name`:
/// the language's spelling of a local of a forge kind, with one more trailing
/// `_` where its stem is one of [`bare_calls`] that this spelling leaves as it
/// is (Python's spelling already shifts `len`, and not `range`). A shift, as
/// every spelling of a local is, so no two names meet.
fn local_spelling(name: &str, language: Language) -> String {
    let spelled = forge_local_id(name, language);
    let stem = spelled.trim_end_matches('_');
    let hides = bare_calls(language)
        .iter()
        .any(|&word| word == stem && forge_local_id(word, language) == word);
    if hides {
        format!("{spelled}_")
    } else {
        spelled
    }
}

/// How `language` spells the field of the graph output `name`: Go's is
/// exported, so the caller's package reads it.
fn field_spelling(name: &str, language: Language) -> String {
    match language {
        Language::Go => filters::to_pascal_case(name.to_string()),
        Language::Rust
        | Language::C11
        | Language::Cpp
        | Language::Kotlin
        | Language::Python
        | Language::Swift => forge_local_id(name, language),
    }
}

/// The type of the outputs of the graph `graph` in `language`: Swift's is a
/// member of the unit's caseless enum, and C's a typedef of the unit's own
/// prefix, since C has one scope for every header a unit includes.
fn outputs_spelling(graph: &str, language: Language) -> String {
    match language {
        Language::C11 => format!("{}_outputs_t", filters::to_snake_case(graph.to_string())),
        Language::Swift => "Outputs".to_string(),
        Language::Rust | Language::Cpp | Language::Go | Language::Kotlin | Language::Python => {
            format!("{}Outputs", filters::to_pascal_case(graph.to_string()))
        }
    }
}

/// A name of the unit's own scope, `upper` in upper snake case: C and C++
/// prefix it with the graph's own, since C has one scope for every header a
/// unit includes and the macros those headers define are spelled the same
/// way; Go prefixes it with `sce_`, which keeps it in the package, where a
/// caller cannot write to it, and apart from every local, whose spelling
/// shifts a name of that prefix.
fn module_spelling(graph: &str, upper: String, language: Language) -> String {
    match language {
        Language::C11 | Language::Cpp => {
            format!(
                "{}_{upper}",
                filters::to_upper_snake_case(graph.to_string())
            )
        }
        Language::Go => format!("sce_{upper}"),
        Language::Rust | Language::Kotlin | Language::Python | Language::Swift => upper,
    }
}

/// The names a unit writes in one scope, each held apart from the others and
/// from the words its language reserves.
#[derive(Clone)]
struct Scope {
    language: Language,
    taken: BTreeMap<String, String>,
}

impl Scope {
    fn new(language: Language) -> Scope {
        Scope {
            language,
            taken: BTreeMap::new(),
        }
    }

    /// Take `spelled` for `what`.
    fn take(&mut self, spelled: &str, what: String) -> Result<(), String> {
        let language = language_name(self.language);
        if crate::reader_names::is_reserved_word(self.language, spelled) {
            return Err(format!(
                "{what} is `{spelled}` in {language}, a word {language} reserves"
            ));
        }
        if let Some(first) = self.taken.get(spelled) {
            return Err(format!(
                "{first} and {what} are both `{spelled}` in {language}"
            ));
        }
        self.taken.insert(spelled.to_string(), what);
        Ok(())
    }
}

/// The names the unit of a graph writes, each a lane's spelling of a name of
/// the document.
struct Names {
    /// The function the graph is.
    function: String,
    /// The type of its outputs.
    outputs: String,
    /// The parameter or the local of each value that no CONST defines, by its
    /// name.
    locals: BTreeMap<String, String>,
    /// The constant of each CONST, by the value it defines.
    constants: BTreeMap<String, String>,
    /// The constants of the least and the most value of each element of a
    /// graph input whose elements' domains differ, by its name.
    bounds: BTreeMap<String, (String, String)>,
    /// The field of each graph output, by its name.
    fields: BTreeMap<String, String>,
}

impl Names {
    /// The names of `model`'s unit in `language`, or why two names of the
    /// document are one name there, or a name is a word it reserves. The
    /// function, the type of the outputs and the constants share the unit's
    /// scope; a parameter or a local may not hide a name of the unit the
    /// function reads; a field is of the outputs' own scope.
    fn of(model: &TensorGraphModel, language: Language) -> Result<Names, String> {
        let function = forge_algorithm_symbol(&model.name, language);
        if bare_calls(language).contains(&function.as_str()) {
            let language = language_name(language);
            return Err(format!(
                "the function of the graph {} is `{function}` in {language}, a name its body \
                 calls",
                model.name
            ));
        }
        let outputs = outputs_spelling(&model.name, language);
        let mut module = Scope::new(language);
        module.take(
            &function,
            format!("the function of the graph {}", model.name),
        )?;
        module.take(&outputs, format!("the outputs of the graph {}", model.name))?;
        let mut constants = BTreeMap::new();
        for op in &model.ops {
            if operator_of(&op.operator) == Operator::Const {
                let spelled = module_spelling(&model.name, constant_spelling(&op.output), language);
                module.take(&spelled, format!("the CONST {}", op.output))?;
                constants.insert(op.output.clone(), spelled);
            }
        }
        let mut bounds = BTreeMap::new();
        for port in &model.inputs {
            let elements = checked_elements(port);
            if elements.iter().any(Option::is_some) && uniform(&elements).is_none() {
                let upper = filters::to_upper_snake_case(port.name.clone());
                let (least, most) = (
                    module_spelling(&model.name, format!("SCE_LEAST_{upper}"), language),
                    module_spelling(&model.name, format!("SCE_MOST_{upper}"), language),
                );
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
            let spelled = local_spelling(name, language);
            body.take(&spelled, format!("the value {name}"))?;
            locals.insert(name.to_string(), spelled);
        }
        let mut scope = Scope::new(language);
        let mut fields = BTreeMap::new();
        for port in &model.outputs {
            let spelled = field_spelling(&port.name, language);
            scope.take(&spelled, format!("the output {}", port.name))?;
            fields.insert(port.name.clone(), spelled);
        }
        Ok(Names {
            function,
            outputs,
            locals,
            constants,
            bounds,
            fields,
        })
    }
}

/// The constant of the CONST that defines `name`: its name in upper snake
/// case, held apart from the constants the unit names itself, which begin
/// `SCE_`.
fn constant_spelling(name: &str) -> String {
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

/// Where a lane holds a value of the graph, and by what name.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Source {
    /// The parameter, the constant or the local.
    pub ident: String,
    /// `parameter` for a graph input, `constant` for the output of a CONST
    /// and `local` for the output of any other operator.
    pub held_as: &'static str,
}

/// One term of an offset: `variable` divided by `divisor`, taken modulo
/// `modulus` where there is one, times `step`; where `reversed`, the
/// quotient's distance from the last index below the modulus, which it then
/// has, in its place. The variable is `o`, the offset of the element
/// computed, or the variable of an operator's loop (`c` along MATMUL's
/// inner dimension, `i` along the axis of ARGMAX or of a reduction, `t`
/// and `u` TABLE's entries); each is at least 0, so its division and its
/// modulus are the same in every language, and a reversed term is never
/// below 0.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Part {
    pub variable: &'static str,
    pub divisor: usize,
    pub modulus: Option<usize>,
    pub step: usize,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reversed: bool,
}

/// An element of an argument: the value it is of, the type its elements are
/// held in, and the terms of its offset, whose sum with `base` it is at (0
/// where there is none). A `base` below 0 is read only where the sum is not
/// (PAD's and CONCAT's, the offset of the element before the input's first,
/// and a pool's, the padding before its input).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Read {
    pub from: Source,
    pub held: &'static str,
    pub offset: Vec<Part>,
    #[serde(skip_serializing_if = "is_zero")]
    pub base: i64,
}

/// Whether `value` is 0, a term a lane does not print.
fn is_zero(value: &i64) -> bool {
    *value == 0
}

/// A dimension of a value along which PAD's output pads its input: the
/// element's coordinate along it, `index`, is of the input where it is at
/// least `least` and below `below`, each where it is given.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Within {
    pub index: Part,
    pub least: Option<usize>,
    pub below: Option<usize>,
}

/// An input of CONCAT and the coordinates along the axis it is read at: those
/// below `below` that no input before it holds, every one left for the last,
/// which has no `below`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Piece {
    pub below: Option<usize>,
    pub input: Read,
}

/// An operand of MATMUL and its zero point, which is subtracted from it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Operand {
    pub read: Read,
    pub zero_point: i64,
}

/// A number of RESCALE each channel may have its own of: `one` where every
/// channel has the same, and the channels' own in `each`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PerChannel {
    pub one: Option<i64>,
    pub each: Vec<i64>,
}

impl PerChannel {
    fn of(values: &[i64]) -> PerChannel {
        let one = values
            .first()
            .copied()
            .filter(|&first| values.iter().all(|&value| value == first));
        PerChannel {
            one,
            each: values.to_vec(),
        }
    }
}

/// How RESCALE's scaled result is written to its output (`apply_add_s` of the
/// output's zero point, then `apply_clip_s`, or `apply_clip_u` and the
/// truncation where the output is read unsigned).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum RescaleOutput {
    /// The result plus the zero point, zero-extended, is kept where its bits
    /// under `low_bits` read unsigned are below `most`, and is `most`
    /// otherwise; then truncated to the output's width.
    Unsigned {
        zero_point: i64,
        low_bits: i64,
        most: i64,
    },
    /// The result plus the zero point, clipped to `least` and `most` where
    /// `clip`; an `i32_t` output is proved to hold it unclipped.
    Signed {
        zero_point: i64,
        least: i64,
        most: i64,
        clip: bool,
    },
}

/// RESCALE, an element of its input at a time, in 64 bits, which hold every
/// product of a 32-bit value and multiplier with its rounding: the element
/// (its bits under `mask` read unsigned where there is one) less the input's
/// zero point, times its channel's multiplier, plus `round` where that value
/// is at least 0 and `round_below` where it is below, if they differ, shifted
/// right by its channel's shift; then the output. A channel is the offset of
/// the element modulo `channels`, or the offset itself where every element
/// is a channel and no modulus is given; where every number is one, no
/// channel is read.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Rescale {
    pub input: Read,
    pub mask: Option<i64>,
    pub input_zp: i64,
    pub per_channel: bool,
    pub channels: Option<usize>,
    pub multiplier: PerChannel,
    pub shift: PerChannel,
    pub round: PerChannel,
    pub round_below: Option<PerChannel>,
    pub output: RescaleOutput,
}

/// The check of an input's domain at the function's entry (D7).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum Check {
    /// Every element from `least` to `most`; `least_narrows` and
    /// `most_narrows` say which of them is within the type the element is
    /// held in, the other being that type's own.
    Each {
        least: i64,
        most: i64,
        least_narrows: bool,
        most_narrows: bool,
    },
    /// Each element from its value in the constant `least_ident` to its
    /// value in the constant `most_ident`.
    Table {
        least_ident: String,
        most_ident: String,
    },
}

/// What a step computes, each element of its value at the offset `o`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum Compute {
    /// Every element `value`, read from no argument.
    Fill { value: i64 },
    /// A copy of the array of `from`.
    Copy { from: Source },
    /// An elementwise operator (ADD, SUB, MUL, SELECT, ...): each element
    /// what `operation` computes of the elements of `arguments`, each read
    /// at the offset its broadcast gives.
    Elementwise {
        operation: Operation,
        arguments: Vec<Read>,
        reads_offset: bool,
    },
    /// An element clipped to `least` and `most` (CLAMP).
    Clamp {
        input: Read,
        least: i64,
        most: i64,
        reads_offset: bool,
    },
    /// The sum over `c` below `inner` of the products of the operands less
    /// their zero points, in `accumulator` (MATMUL).
    Matmul {
        first: Operand,
        second: Operand,
        inner: usize,
        accumulator: &'static str,
        reads_offset: bool,
    },
    /// The first `i` below `length` whose element is above every element
    /// before it, starting from `least`, the least value of the input's type
    /// (ARGMAX).
    Argmax {
        input: Read,
        length: usize,
        least: i64,
        reads_offset: bool,
    },
    /// RESCALE.
    Rescale {
        rescale: Box<Rescale>,
        reads_offset: bool,
    },
    /// A reduction (REDUCE_ALL, REDUCE_ANY, REDUCE_MAX, REDUCE_MIN,
    /// REDUCE_SUM): the `length` elements of `input` along the reduced
    /// axis, at `i`, folded as `fold` says from `initial`, which is 1 or 0
    /// for a `bool_t` one. No partial sum leaves `i32_t`, which the check
    /// proved.
    Reduce {
        fold: Fold,
        input: Read,
        length: usize,
        initial: i64,
        reads_offset: bool,
    },
    /// An element looked up in a table (TABLE): an `i8_t` one at `t`, its
    /// value plus 128, in `entry`; an `i16_t` one at `t`, its value plus
    /// 32768 shifted right by 7, interpolated toward `next` at `u`, `t + 1`,
    /// by its 7 low bits, where `next` is given. No slope between two entries
    /// leaves `i16_t`, which the check proved.
    Table {
        input: Read,
        entry: Read,
        next: Option<Read>,
        reads_offset: bool,
    },
    /// The element of `input` at the offset the element's own index reads,
    /// moved without a conversion (REVERSE, SLICE, TILE, TRANSPOSE).
    Rearrange { input: Read, reads_offset: bool },
    /// The element of `input` where the element's coordinate along each of
    /// `within` is of the input, and `pad` where one is not (PAD).
    Pad {
        input: Read,
        within: Vec<Within>,
        pad: i64,
        reads_offset: bool,
    },
    /// The element of the first of `pieces` whose `below` the element's
    /// coordinate along the axis, `along`, is below, of the last where none
    /// is (CONCAT).
    Concat {
        along: Part,
        pieces: Vec<Piece>,
        reads_offset: bool,
    },
    /// The element of `input` whose row is the element of `index` at `k`,
    /// the first row read from it, beside the row the element is of among
    /// those (GATHER).
    Gather {
        input: Read,
        index: Read,
        reads_offset: bool,
    },
    /// The element of `from` where no index writes the element's row `at`,
    /// and otherwise the element of `input` of the row `i` that writes it:
    /// of the `length` rows of its batch, the one whose index, the element of
    /// `index`, with `row`, its place among the rows of that index, is `at`
    /// (SCATTER). The check showed that no two rows write one element, so the
    /// first that does is the one.
    Scatter {
        from: Read,
        index: Read,
        input: Read,
        length: usize,
        row: Option<Part>,
        at: Part,
        reads_offset: bool,
    },
    /// AVG_POOL2D or MAX_POOL2D ([`Pool`]).
    Pool { pool: Box<Pool>, reads_offset: bool },
    /// CONV2D, CONV3D, DEPTHWISE_CONV2D or TRANSPOSE_CONV2D ([`Conv`]).
    Conv { conv: Box<Conv>, reads_offset: bool },
    /// RESIZE ([`Resize`]).
    Resize {
        resize: Box<Resize>,
        reads_offset: bool,
    },
}

/// A spatial dimension of the window of a pooling step: the window's first
/// coordinate along it in the padded input, `start`, the output's
/// coordinate times the stride (0 where the output has one coordinate along
/// it), and its `kernel` coordinates from there, `y` along the rows and
/// `x` along the columns. A coordinate is of the input where it is at least
/// `least`, the padding before the input, and below `below`, that and the
/// input's extent, each given where a window reaches past it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Span {
    pub start: Option<Part>,
    pub kernel: usize,
    pub least: Option<usize>,
    pub below: Option<usize>,
}

/// How a pooling step folds the elements of its window the input holds.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum PoolFold {
    /// The greatest, from `least`, the least value of the type (MAX_POOL2D).
    Max { least: i64 },
    /// The sum of the elements less `input_zp`, times the multiplier, plus
    /// the rounding term, shifted right by the shift that divide by the
    /// number of the window's elements (`reciprocal_scale`, then
    /// `apply_scale_32`), each picked by the window's place among the
    /// output's spatial coordinates, `position`, where they differ; then
    /// plus `output_zp`, clipped to `least` and `most` (AVG_POOL2D). The
    /// check proved the sum a value of `i32_t`, so its product by a
    /// multiplier below `1 << 31` with the rounding term is within 64 bits.
    Average {
        input_zp: i64,
        output_zp: i64,
        least: i64,
        most: i64,
        multiplier: PerChannel,
        round: PerChannel,
        shift: PerChannel,
        position: Option<Part>,
    },
}

/// A pooling step: each element the fold of the elements of `input` its
/// window holds, `input` read at the coordinates `y` and `x` of the
/// padded input, its `base` moving them back by the padding before it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Pool {
    pub input: Read,
    pub rows: Span,
    pub columns: Span,
    pub fold: PoolFold,
}

/// A spatial dimension of the window of a convolution's step, the tap's
/// coordinate `name` (`d`, `y` or `x`) of the input moved by an
/// origin: `start`, the output's coordinate times the stride, plus `shift`,
/// plus `tap`, the weight's coordinate of the tap `t` times the dilation,
/// or less it where the window is turned around (`descending`,
/// TRANSPOSE_CONV2D). The coordinate is of the input where it is at least
/// `least` and below `below`, each given where a window reaches past it,
/// and a multiple of `every`, TRANSPOSE_CONV2D's stride, where it is
/// above 1; each term is left out where it is 0.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Reach {
    pub name: &'static str,
    pub start: Option<Part>,
    pub shift: usize,
    pub tap: Option<Part>,
    pub descending: bool,
    pub least: Option<usize>,
    pub below: Option<usize>,
    pub every: Option<usize>,
    /// Whether any of `least`, `below` and `every` is given.
    pub guarded: bool,
}

/// A convolution's step: each element the sum, in `accumulator`, over the
/// `taps` of its window `sce_t` whose coordinates along `reaches` are of
/// the input, of the input's element less its zero point times the weight's
/// less its zero point, plus the bias of its channel. The check proved every
/// partial sum and the result values of `out_t`, which `accumulator`
/// holds.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Conv {
    pub input: Operand,
    pub weight: Operand,
    pub bias: Read,
    pub reaches: Vec<Reach>,
    /// Whether a reach keeps a tap off the input.
    pub guarded: bool,
    pub taps: usize,
    pub accumulator: &'static str,
}

/// A spatial dimension of RESIZE's output sampled on its input's: the
/// sample `sce_{name}s`, the output's coordinate `start` times the scale's
/// denominator, left out where the output has one coordinate along it, plus
/// `add`, the offset moved past 0 by the numerator `unit`, and for
/// NEAREST_NEIGHBOR by half a unit more; and its quotient by `unit`,
/// `sce_{name}q`, one past the input's coordinate at or before the
/// position, or the nearest. The coordinate before it is held at 0 where
/// the quotient may be 0 (`lift`), and a coordinate at `cap`, the input's
/// last, where it may pass it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Sample {
    pub name: &'static str,
    pub start: Option<Part>,
    pub add: usize,
    pub unit: usize,
    pub lift: bool,
    pub cap: Option<usize>,
}

/// What RESIZE reads at its samples: the input's element nearest the
/// position (NEAREST_NEIGHBOR), at the coordinates `sce_y` and `sce_x`;
/// or the four around it (BILINEAR), `corners` at `sce_y0` and `sce_x0`,
/// `sce_y0` and `sce_x1`, `sce_y1` and `sce_x0`, and `sce_y1` and
/// `sce_x1`, each by its weight in `accumulator`, the mode's `out_t`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum ResizeRead {
    Nearest {
        input: Read,
    },
    Bilinear {
        corners: Vec<Read>,
        accumulator: &'static str,
    },
}

/// RESIZE's step: its rows and its columns sampled on the input's, and
/// what it reads at the samples.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Resize {
    pub rows: Sample,
    pub columns: Sample,
    pub read: ResizeRead,
}

/// How a reduction folds an element into its accumulator: AND, OR, the
/// greater, the lesser, the sum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Fold {
    All,
    Any,
    Max,
    Min,
    Sum,
}

impl Fold {
    /// The fold of `reduction`.
    fn of(reduction: Reduction) -> Fold {
        match reduction {
            Reduction::All => Fold::All,
            Reduction::Any => Fold::Any,
            Reduction::Max => Fold::Max,
            Reduction::Min => Fold::Min,
            Reduction::Sum => Fold::Sum,
        }
    }
}

/// How CAST converts an element between the types of PRO-INT, decided once
/// from its pair of types and `input_unsigned`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "name", rename_all = "kebab-case")]
pub(crate) enum Conversion {
    /// An integer to `bool_t`: whether it is not 0.
    ToBool,
    /// A `bool_t` to an integer: 1 or 0.
    FromBool,
    /// An integer to a wider one, sign extended: the value itself.
    Keep,
    /// An integer to a narrower one: its low bits as the output's type.
    Wrap,
    /// An integer read unsigned, to a wider one: its bits, `mask` the
    /// input's every bit.
    ZeroExtend { mask: i64 },
}

impl Conversion {
    /// The conversion of CAST from `in_t` to `out_t`, which differ.
    fn of(in_t: DType, out_t: DType, input_unsigned: bool) -> Conversion {
        if out_t == DType::Bool {
            Conversion::ToBool
        } else if in_t == DType::Bool {
            Conversion::FromBool
        } else if out_t.width() <= in_t.width() {
            Conversion::Wrap
        } else if input_unsigned {
            Conversion::ZeroExtend {
                mask: in_t.maximum_u(),
            }
        } else {
            Conversion::Keep
        }
    }
}

/// What an elementwise step computes of its arguments' elements, as its
/// operation function in TOSA 1.1.0 computes it where no `REQUIRE` fails,
/// which the check proved: an integer argument is read widened to 64 bits,
/// in which no operation below leaves 64 bits, and a `bool_t` one as it is
/// held. Where a result is written to a narrower type it fits it, but for
/// the operations that keep its low bits (`wraps`, and the logical shifts),
/// which a lane writes as the two's complement of the type it is held in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "name", rename_all = "kebab-case")]
pub(crate) enum Operation {
    /// `first + second`.
    Add,
    /// `first - second`.
    Sub,
    /// The greater of the two.
    Maximum,
    /// The lesser of the two.
    Minimum,
    /// The bits of both, of either, of exactly one.
    BitwiseAnd,
    BitwiseOr,
    BitwiseXor,
    /// Both, either, exactly one, of two `bool`s.
    LogicalAnd,
    LogicalOr,
    LogicalXor,
    /// `first / second` rounded toward zero; `second` is never 0.
    Intdiv,
    /// `first * second`: its low bits as the type where `wraps` (an
    /// `i32_t` product, shift 0), and with `scale` the product shifted
    /// right with rounding (an `i32_t` product, shift above 0).
    Mul {
        scale: Option<Scale>,
        wraps: bool,
    },
    /// `first >> second`, the shift of a signed value, which rounds toward
    /// negative infinity; with `round`, plus bit `second - 1` of `first`
    /// where `second` is above 0.
    ArithmeticRightShift {
        round: bool,
    },
    /// `first << second`, its low bits as the type.
    LogicalLeftShift,
    /// The bits of `first` read unsigned, shifted right by `second`, their
    /// low bits as the type.
    LogicalRightShift,
    /// Whether `first == second`, `first > second`, `first >= second`.
    Equal,
    Greater,
    GreaterEqual,
    /// The magnitude of `first`, which is never the least value of its type.
    Abs,
    /// The bits of `first` inverted.
    BitwiseNot,
    /// The number of zero bits above the highest set bit of the 32 bits of
    /// `first`, 32 for 0.
    Clz,
    /// Not `first`, a `bool`.
    LogicalNot,
    /// `-(first - input_zp) + output_zp`, clipped to `least` and `most`.
    Negate {
        input_zp: i64,
        output_zp: i64,
        least: i64,
        most: i64,
    },
    /// `second` where the `bool` `first` holds, `third` otherwise.
    Select,
    /// `first` converted as CAST converts it.
    Cast {
        conversion: Conversion,
    },
}

/// MUL's shift of an `i32_t` product: `((product >> pre) + round) >>
/// shift`, which is TOSA's `(product + (1 << (s - 1))) >> s`; a shift `s` of
/// 63 is written with `pre` 1, `round` `1 << 61` and `shift` 62, so the sum
/// stays within 64 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct Scale {
    pub pre: i64,
    pub round: i64,
    pub shift: i64,
}

impl Scale {
    /// The scale of a shift `shift` from 1 to 63.
    fn of(shift: i64) -> Scale {
        let (pre, shift) = if shift == 63 { (1, 62) } else { (0, shift) };
        Scale {
            pre,
            round: 1 << (shift - 1),
            shift,
        }
    }
}

/// A parameter of the function, a graph input.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Param {
    pub name: String,
    pub ident: String,
    pub held: &'static str,
    pub size: usize,
    pub dtype: String,
    pub shape: String,
    pub check: Option<Check>,
}

/// A constant of the unit: a CONST's tensor, or the least or the most value
/// of each element of an input whose elements' domains differ.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Table {
    pub ident: String,
    pub held: &'static str,
    pub size: usize,
    pub values: Vec<i64>,
    pub doc: String,
}

/// One operator the function computes, in the order the document writes
/// them.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Step {
    pub name: String,
    pub ident: String,
    pub operator: &'static str,
    pub held: &'static str,
    pub size: usize,
    pub compute: Compute,
}

/// A field of the outputs, a graph output, and the value it is.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Field {
    pub name: String,
    pub ident: String,
    pub held: &'static str,
    pub size: usize,
    pub dtype: String,
    pub shape: String,
    pub value: Source,
}

/// The unit of a graph, as a lane's template spells it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Unit {
    pub graph: String,
    pub function: String,
    pub outputs_type: String,
    pub fails: bool,
    pub params: Vec<Param>,
    /// The bounds of each input whose elements' domains differ, before the
    /// CONSTs.
    pub bounds: Vec<Table>,
    pub constants: Vec<Table>,
    pub steps: Vec<Step>,
    pub fields: Vec<Field>,
    /// Each parameter no step and no check reads.
    pub unread: Vec<String>,
}

/// A value of the graph as the unit holds it.
struct Value<'a> {
    dtype: DType,
    shape: &'a [usize],
    source: Source,
}

impl Value<'_> {
    /// Its element at `offset`.
    fn read(&self, offset: &Offset) -> Read {
        self.read_from(offset, 0)
    }

    /// Its element at `offset` moved by `base`.
    fn read_from(&self, offset: &Offset, base: i64) -> Read {
        Read {
            from: self.source.clone(),
            held: held(self.dtype),
            offset: offset.parts.clone(),
            base,
        }
    }
}

/// Each value of a graph as the unit holds it, by its name.
type Values<'m> = BTreeMap<&'m str, Value<'m>>;

/// What an operator computes, and the values it reads.
type Lowered<'m> = (Compute, BTreeSet<&'m str>);

/// One dimension of the value an operator computes, as an argument is read
/// along it: its stride in the value, its extent, and the stride the
/// argument's offset steps by along it, 0 where the argument is broadcast
/// along it or does not have it.
struct Dimension {
    stride: usize,
    extent: usize,
    step: usize,
}

/// The offset an argument is read at for the element of the value at `o`,
/// and whether it reads `o`.
struct Offset {
    parts: Vec<Part>,
    reads_offset: bool,
}

/// The offset of the element of an argument that the element at `o` of a
/// value of `size` elements reads, along `dimensions`, and along each of
/// `terms`, a variable of a loop of the operator with the stride it steps by.
/// A dimension of extent 1 or of step 0 is left out, and two the argument
/// holds in the order the value holds them are read as one, so an argument
/// of the value's own shape is read at `o`.
fn offset(size: usize, dimensions: Vec<Dimension>, terms: &[(&'static str, usize)]) -> Offset {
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
    let mut parts: Vec<Part> = merged
        .iter()
        .rev()
        .map(|dimension| Part {
            variable: "o",
            divisor: dimension.stride,
            modulus: (dimension.stride * dimension.extent < size).then_some(dimension.extent),
            step: dimension.step,
            reversed: false,
        })
        .collect();
    let reads_offset = !parts.is_empty();
    parts.extend(
        terms
            .iter()
            .filter(|&&(_, step)| step != 0)
            .map(|&(variable, step)| Part {
                variable,
                divisor: 1,
                modulus: None,
                step,
                reversed: false,
            }),
    );
    Offset {
        parts,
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

/// The value the input `name` of `op` reads, by its name.
fn argument<'m, 'v>(
    op: &'m TensorOp,
    values: &'v Values<'m>,
    name: &str,
) -> (&'m str, &'v Value<'m>) {
    let value = value_named(op, name);
    (value, &values[value])
}

/// What `op`, an operator other than CONST, computes, and the values it
/// reads.
fn lower<'m>(
    op: &'m TensorOp,
    operator: Operator,
    values: &Values<'m>,
    constants: &Constants,
) -> Result<Lowered<'m>, String> {
    let size = size_of(&op.shape)?;
    if size == 0 {
        return Ok((Compute::Fill { value: 0 }, BTreeSet::new()));
    }
    let shape = op.shape.as_slice();
    let named = |name: &str| argument(op, values, name);
    match operator {
        Operator::Const => Err("a CONST is a constant of the unit, not a step".to_string()),
        Operator::ConstShape => Err(
            "a CONST_SHAPE is read where its value is written, never a step of the unit"
                .to_string(),
        ),
        Operator::Slice => {
            let (read, input) = named("input1");
            let start = constant_of(constants, op, value_named(op, "start"))?.values();
            let input_strides = strides(input.shape);
            let at = offset(size, read_along(shape, &input_strides), &[]);
            let base = signed_offset(
                start
                    .iter()
                    .zip(&input_strides)
                    .map(|(&from, &step)| (from, step)),
            )?;
            Ok((
                Compute::Rearrange {
                    input: input.read_from(&at, base),
                    reads_offset: at.reads_offset,
                },
                BTreeSet::from([read]),
            ))
        }
        Operator::Tile => {
            let (read, input) = named("input1");
            // The coordinate along a dimension is the output's modulo the
            // input's extent, which divides the output's; no dimension is
            // merged with another.
            let parts: Vec<Part> = shape
                .iter()
                .zip(strides(shape))
                .zip(input.shape.iter().zip(strides(input.shape)))
                .filter(|&(_, (&input_extent, _))| input_extent > 1)
                .map(|((&extent, stride), (&input_extent, step))| Part {
                    variable: "o",
                    divisor: stride,
                    modulus: (input_extent < extent || stride * extent < size)
                        .then_some(input_extent),
                    step,
                    reversed: false,
                })
                .collect();
            let at = Offset {
                reads_offset: !parts.is_empty(),
                parts,
            };
            Ok((
                Compute::Rearrange {
                    input: input.read(&at),
                    reads_offset: at.reads_offset,
                },
                BTreeSet::from([read]),
            ))
        }
        Operator::Pad => pad(op, named("input1"), size, constants),
        Operator::Concat => concat(op, values, size),
        Operator::Gather => gather(op, named("values"), named("indices"), size, constants),
        Operator::AvgPool2d | Operator::MaxPool2d => {
            pool(op, operator, named("input"), size, constants)
        }
        Operator::Resize => resize(op, named("input"), size, constants),
        Operator::Conv2d
        | Operator::Conv3d
        | Operator::DepthwiseConv2d
        | Operator::TransposeConv2d => convolution(
            op,
            operator,
            [named("input"), named("weight"), named("bias")],
            size,
            constants,
        ),
        Operator::Scatter => scatter(
            op,
            [named("values_in"), named("indices"), named("input")],
            size,
            constants,
        ),
        Operator::Identity | Operator::Reshape => {
            let (read, input) = named("input1");
            Ok((
                Compute::Copy {
                    from: input.source.clone(),
                },
                BTreeSet::from([read]),
            ))
        }
        Operator::Clamp => {
            let (read, input) = named("input");
            let at = same(shape, size);
            Ok((
                Compute::Clamp {
                    input: input.read(&at),
                    least: integer(op, "min_val"),
                    most: integer(op, "max_val"),
                    reads_offset: at.reads_offset,
                },
                BTreeSet::from([read]),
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
                return Ok((Compute::Fill { value: 0 }, BTreeSet::new()));
            }
            let least = match input.dtype {
                DType::I8 | DType::I16 => input.dtype.minimum_s(),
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
                &[("i", input_strides[along])],
            );
            Ok((
                Compute::Argmax {
                    input: input.read(&at),
                    length,
                    least,
                    reads_offset: at.reads_offset,
                },
                BTreeSet::from([read]),
            ))
        }
        Operator::Cast => {
            let (read, input) = named("input");
            let at = same(shape, size);
            let conversion = Conversion::of(
                input.dtype,
                dtype_of(&op.dtype),
                boolean(op, "input_unsigned"),
            );
            Ok((
                Compute::Elementwise {
                    operation: Operation::Cast { conversion },
                    arguments: vec![input.read(&at)],
                    reads_offset: at.reads_offset,
                },
                BTreeSet::from([read]),
            ))
        }
        Operator::ReduceAll
        | Operator::ReduceAny
        | Operator::ReduceMax
        | Operator::ReduceMin
        | Operator::ReduceSum => reduce(op, operator, named("input"), size),
        Operator::Reverse => {
            let (read, input) = named("input1");
            let along = usize::try_from(axis(op))
                .ok()
                .filter(|&along| along < shape.len())
                .ok_or_else(|| "REVERSE's axis is no dimension of its input".to_string())?;
            let extent = shape[along];
            let value_strides = strides(shape);
            // The reversed dimension is a term of its own, which no other
            // dimension merges with; one of extent 1 is read as it is.
            let at = offset(
                size,
                shape
                    .iter()
                    .zip(&value_strides)
                    .enumerate()
                    .filter(|&(dimension, _)| dimension != along || extent == 1)
                    .map(|(_, (&extent, &stride))| Dimension {
                        stride,
                        extent,
                        step: stride,
                    })
                    .collect(),
                &[],
            );
            let mut parts = at.parts;
            if extent > 1 {
                let stride = value_strides[along];
                parts.push(Part {
                    variable: "o",
                    divisor: stride,
                    modulus: Some(extent),
                    step: stride,
                    reversed: true,
                });
            }
            let at = Offset {
                reads_offset: !parts.is_empty(),
                parts,
            };
            Ok((
                Compute::Rearrange {
                    input: input.read(&at),
                    reads_offset: at.reads_offset,
                },
                BTreeSet::from([read]),
            ))
        }
        Operator::Transpose => {
            let (read, input) = named("input1");
            let input_strides = strides(input.shape);
            let at = offset(
                size,
                shape
                    .iter()
                    .zip(strides(shape))
                    .zip(perms(op))
                    .map(|((&extent, stride), from)| {
                        let from = usize::try_from(from)
                            .map_err(|_| "TRANSPOSE's perms names no dimension".to_string())?;
                        Ok(Dimension {
                            stride,
                            extent,
                            step: input_strides[from],
                        })
                    })
                    .collect::<Result<Vec<Dimension>, String>>()?,
                &[],
            );
            Ok((
                Compute::Rearrange {
                    input: input.read(&at),
                    reads_offset: at.reads_offset,
                },
                BTreeSet::from([read]),
            ))
        }
        Operator::Table => {
            let (read, input) = named("input1");
            let (entries, table) = named("table");
            let at = same(shape, size);
            let at_variable = |variable: &'static str| Offset {
                parts: vec![Part {
                    variable,
                    divisor: 1,
                    modulus: None,
                    step: 1,
                    reversed: false,
                }],
                reads_offset: false,
            };
            let next = match input.dtype {
                DType::I8 => None,
                DType::I16 => Some(table.read(&at_variable("u"))),
                other => return Err(format!("TABLE reads no {}", other.name())),
            };
            Ok((
                Compute::Table {
                    input: input.read(&at),
                    entry: table.read(&at_variable("t")),
                    next,
                    reads_offset: at.reads_offset,
                },
                BTreeSet::from([read, entries]),
            ))
        }
        elementwise => lower_elementwise(op, elementwise, values, constants, size),
    }
}

/// The dimensions of a value of `shape` an argument whose strides are
/// `steps` is read along, each at its own coordinate.
fn read_along(shape: &[usize], steps: &[usize]) -> Vec<Dimension> {
    shape
        .iter()
        .zip(strides(shape))
        .zip(steps)
        .map(|((&extent, stride), &step)| Dimension {
            stride,
            extent,
            step,
        })
        .collect()
}

/// The offset of the element each of `coordinates` with its stride names,
/// the sum of their products, as a lane's signed term; the check held each
/// coordinate inside its value.
fn signed_offset(coordinates: impl Iterator<Item = (i64, usize)>) -> Result<i64, String> {
    coordinates
        .map(|(coordinate, stride)| {
            i64::try_from(stride)
                .ok()
                .and_then(|stride| coordinate.checked_mul(stride))
        })
        .try_fold(0i64, |sum, term| sum.checked_add(term?))
        .ok_or_else(|| "an offset outside i64".to_string())
}

/// The coordinate of the element at `o` of a value of `shape` and `size`
/// elements along `dimension`.
fn coordinate(shape: &[usize], size: usize, dimension: usize) -> Part {
    let stride = strides(shape)[dimension];
    let extent = shape[dimension];
    Part {
        variable: "o",
        divisor: stride,
        modulus: (stride * extent < size).then_some(extent),
        step: 1,
        reversed: false,
    }
}

/// PAD: each element of the output at the input's offset less the padding
/// before it, where its coordinate along every padded dimension is of the
/// input, and `pad_const` where one is not; a PAD of no padding reads its
/// input at the output's own offset.
fn pad<'m>(
    op: &'m TensorOp,
    (read, input): (&'m str, &Value<'_>),
    size: usize,
    constants: &Constants,
) -> Result<Lowered<'m>, String> {
    let shape = op.shape.as_slice();
    let padding = constant_of(constants, op, value_named(op, "padding"))?.values();
    let pad = scalar(constants, op, "pad_const")?;
    let input_strides = strides(input.shape);
    let at = offset(size, read_along(shape, &input_strides), &[]);
    let base = signed_offset(
        padding
            .iter()
            .step_by(2)
            .zip(&input_strides)
            .map(|(&lead, &step)| (-lead, step)),
    )?;
    let mut within = Vec::new();
    let (pairs, _) = padding.as_chunks::<2>();
    for (dimension, (&[before, after], &input_extent)) in pairs.iter().zip(input.shape).enumerate()
    {
        let lead = usize::try_from(before).map_err(|_| "a padding below 0".to_string())?;
        if before == 0 && after == 0 {
            continue;
        }
        within.push(Within {
            index: coordinate(shape, size, dimension),
            least: (lead > 0).then_some(lead),
            below: (after > 0).then_some(lead + input_extent),
        });
    }
    let reads = BTreeSet::from([read]);
    if within.is_empty() {
        return Ok((
            Compute::Rearrange {
                input: input.read(&at),
                reads_offset: at.reads_offset,
            },
            reads,
        ));
    }
    Ok((
        Compute::Pad {
            input: input.read_from(&at, base),
            within,
            pad,
            reads_offset: true,
        },
        reads,
    ))
}

/// CONCAT: each element of the output read from the input that holds its
/// coordinate along the axis, at that input's offset of the element moved
/// back by the inputs before it; an input of no element along the axis is
/// read nowhere, and a CONCAT of one input that has elements reads it at the
/// output's own index.
fn concat<'m>(op: &'m TensorOp, values: &Values<'m>, size: usize) -> Result<Lowered<'m>, String> {
    let shape = op.shape.as_slice();
    let along = usize::try_from(axis(op))
        .ok()
        .filter(|&along| along < shape.len())
        .ok_or_else(|| "CONCAT's axis is no dimension of its output".to_string())?;
    let mut pieces: Vec<Piece> = Vec::new();
    let mut reads = BTreeSet::new();
    let mut start = 0usize;
    for name in values_named(op, "input1") {
        let input = &values[name];
        let extent = input.shape[along];
        if extent == 0 {
            continue;
        }
        let input_strides = strides(input.shape);
        let at = offset(size, read_along(shape, &input_strides), &[]);
        let base = i64::try_from(start * input_strides[along])
            .map(|before| -before)
            .map_err(|_| "an offset outside i64".to_string())?;
        start += extent;
        pieces.push(Piece {
            below: Some(start),
            input: input.read_from(&at, base),
        });
        reads.insert(name);
    }
    if let Some(last) = pieces.last_mut() {
        last.below = None;
    }
    if let [only] = pieces.as_slice() {
        return Ok((
            Compute::Rearrange {
                reads_offset: !only.input.offset.is_empty(),
                input: only.input.clone(),
            },
            reads,
        ));
    }
    Ok((
        Compute::Concat {
            along: coordinate(shape, size, along),
            pieces,
            reads_offset: true,
        },
        reads,
    ))
}

/// The number of rows GATHER or SCATTER reads or writes from each index,
/// `row_count`, 1 where the graph leaves it out.
fn row_count(op: &TensorOp, constants: &Constants) -> Result<usize, String> {
    if op.argument("row_count").is_none() {
        return Ok(1);
    }
    usize::try_from(scalar(constants, op, "row_count")?)
        .ok()
        .filter(|&rows| rows > 0)
        .ok_or_else(|| format!("row_count of <sce:op output=\"{}\"> is below 1", op.output))
}

/// GATHER of `values`, `[N,K,C]`, at `indices`, `[N,W]`: the output,
/// `[N,W*row_count,C]`, read as `[N,W,row_count,C]`, each element the
/// element of `values` of its batch and its channel in the row its index,
/// `k`, the element of `indices` of its batch and its index, gives with
/// its place among that index's rows.
fn gather<'m>(
    op: &'m TensorOp,
    (read, values): (&'m str, &Value<'_>),
    (index, indices): (&'m str, &Value<'_>),
    size: usize,
    constants: &Constants,
) -> Result<Lowered<'m>, String> {
    let rows = row_count(op, constants)?;
    let (n, k, c) = (values.shape[0], values.shape[1], values.shape[2]);
    let w = indices.shape[1];
    let along = |steps: [usize; 4]| {
        [w * rows * c, rows * c, c, 1]
            .into_iter()
            .zip([n, w, rows, c])
            .zip(steps)
            .map(|((stride, extent), step)| Dimension {
                stride,
                extent,
                step,
            })
            .collect::<Vec<Dimension>>()
    };
    let at = offset(size, along([k * c, 0, c, 1]), &[("k", c)]);
    let at_index = offset(size, along([w, 1, 0, 0]), &[]);
    Ok((
        Compute::Gather {
            input: values.read(&at),
            index: indices.read(&at_index),
            reads_offset: at.reads_offset || at_index.reads_offset,
        },
        BTreeSet::from([read, index]),
    ))
}

/// SCATTER of `input`, `[N,W*row_count,C]`, into `values_in`,
/// `[N,K,C]`, at `indices`, `[N,W]`: each element of the output read as
/// `values_in`'s, or as the element of `input` of its batch and its channel
/// in the row `i` of the `W*row_count` of its batch whose index, the
/// element of `indices` at `i / row_count`, with `i % row_count` is the
/// element's row. Where no row is written, or no element of one, the output
/// is `values_in`.
fn scatter<'m>(
    op: &'m TensorOp,
    [(base, values_in), (index, indices), (written, input)]: [(&'m str, &Value<'_>); 3],
    size: usize,
    constants: &Constants,
) -> Result<Lowered<'m>, String> {
    let rows = row_count(op, constants)?;
    let shape = op.shape.as_slice();
    let (n, k, c) = (shape[0], shape[1], shape[2]);
    let w = indices.shape[1];
    let length = w * rows;
    let from = same(shape, size);
    if length == 0 || c == 0 {
        return Ok((
            Compute::Rearrange {
                input: values_in.read(&from),
                reads_offset: from.reads_offset,
            },
            BTreeSet::from([base]),
        ));
    }
    let along = |steps: [usize; 3]| {
        [k * c, c, 1]
            .into_iter()
            .zip([n, k, c])
            .zip(steps)
            .map(|((stride, extent), step)| Dimension {
                stride,
                extent,
                step,
            })
            .collect::<Vec<Dimension>>()
    };
    let mut at_index = offset(size, along([w, 0, 0]), &[]);
    at_index.parts.push(Part {
        variable: "i",
        divisor: rows,
        modulus: None,
        step: 1,
        reversed: false,
    });
    let at_input = offset(size, along([length * c, 0, 1]), &[("i", c)]);
    Ok((
        Compute::Scatter {
            from: values_in.read(&from),
            index: indices.read(&at_index),
            input: input.read(&at_input),
            length,
            row: (rows > 1).then_some(Part {
                variable: "i",
                divisor: 1,
                modulus: Some(rows),
                step: 1,
                reversed: false,
            }),
            at: coordinate(shape, size, 1),
            reads_offset: true,
        },
        BTreeSet::from([base, index, written]),
    ))
}

/// AVG_POOL2D or MAX_POOL2D of `input`, `[N,IH,IW,C]`, into the output,
/// `[N,OH,OW,C]` ([`Pool`]): each element's window along the rows begins
/// at its row times `stride_y` in the input padded by `pad_top` above, and
/// along the columns at its column times `stride_x` past `pad_left`; the
/// input is read at its batch and its channel. AVG_POOL2D divides each sum by
/// the number of elements its window holds, which is the same for every
/// window where no window reaches into the padding.
fn pool<'m>(
    op: &'m TensorOp,
    operator: Operator,
    (read, input): (&'m str, &Value<'_>),
    size: usize,
    constants: &Constants,
) -> Result<Lowered<'m>, String> {
    let shape = op.shape.as_slice();
    let window = PoolWindow::of(op);
    let extents = |values: &[i32], name: &str| -> Result<Vec<usize>, String> {
        values
            .iter()
            .map(|&value| {
                usize::try_from(value)
                    .map_err(|_| format!("{name} of <sce:op output=\"{}\"> is below 0", op.output))
            })
            .collect()
    };
    let (kernel, stride, pad) = (
        extents(&window.kernel, "kernel")?,
        extents(&window.stride, "stride")?,
        extents(&window.pad, "pad")?,
    );
    let (n, c) = (input.shape[0], input.shape[3]);
    let (input_extent, output_extent) = ([input.shape[1], input.shape[2]], [shape[1], shape[2]]);
    let iw = input_extent[1];
    let at = offset(
        size,
        vec![
            Dimension {
                stride: output_extent[0] * output_extent[1] * c,
                extent: n,
                step: input_extent[0] * iw * c,
            },
            Dimension {
                stride: 1,
                extent: c,
                step: 1,
            },
        ],
        &[("y", iw * c), ("x", c)],
    );
    let lead = |axis: usize| -> Result<i64, String> {
        i64::try_from(pad[2 * axis]).map_err(|_| "a padding outside i64".to_string())
    };
    let base = signed_offset([(-lead(0)?, iw * c), (-lead(1)?, c)].into_iter())?;
    let span = |axis: usize| {
        let start = (output_extent[axis] > 1).then(|| Part {
            step: stride[axis],
            ..coordinate(shape, size, axis + 1)
        });
        let before = pad[2 * axis];
        Span {
            start,
            kernel: kernel[axis],
            least: (before > 0).then_some(before),
            below: (pad[2 * axis + 1] > 0).then_some(before + input_extent[axis]),
        }
    };
    let in_out_t = input.dtype;
    let fold = if operator == Operator::MaxPool2d {
        PoolFold::Max {
            least: in_out_t.minimum_s(),
        }
    } else {
        // The number of the input's coordinates along `axis` the window of
        // the output's coordinate `at` holds; the check proved it at least 1.
        let held = |axis: usize, at: usize| {
            let start = at * stride[axis];
            let before = pad[2 * axis];
            (start + kernel[axis]).min(before + input_extent[axis]) - start.max(before)
        };
        let mut multipliers = Vec::new();
        let mut shifts = Vec::new();
        for oy in 0..output_extent[0] {
            for ox in 0..output_extent[1] {
                let (multiplier, shift) = reciprocal_scale(operator, held(0, oy) * held(1, ox))
                    .map_err(|invalid| invalid.to_string())?;
                multipliers.push(multiplier);
                shifts.push(shift);
            }
        }
        let rounds: Vec<i64> = shifts.iter().map(|&shift| 1i64 << (shift - 1)).collect();
        let (multiplier, round, shift) = (
            PerChannel::of(&multipliers),
            PerChannel::of(&rounds),
            PerChannel::of(&shifts),
        );
        let positions = output_extent[0] * output_extent[1];
        let position = [&multiplier, &round, &shift]
            .into_iter()
            .any(|values| values.one.is_none())
            .then_some(Part {
                variable: "o",
                divisor: c,
                modulus: (c * positions < size).then_some(positions),
                step: 1,
                reversed: false,
            });
        PoolFold::Average {
            input_zp: scalar(constants, op, "input_zp")?,
            output_zp: scalar(constants, op, "output_zp")?,
            least: in_out_t.minimum_s(),
            most: in_out_t.maximum_s(),
            multiplier,
            round,
            shift,
            position,
        }
    };
    let (rows, columns) = (span(0), span(1));
    let reads_offset = at.reads_offset
        || rows.start.is_some()
        || columns.start.is_some()
        || matches!(
            &fold,
            PoolFold::Average {
                position: Some(_),
                ..
            }
        );
    Ok((
        Compute::Pool {
            pool: Box::new(Pool {
                input: input.read_from(&at, base),
                rows,
                columns,
                fold,
            }),
            reads_offset,
        },
        BTreeSet::from([read]),
    ))
}

/// A reduction: each element the fold of the elements of the input along
/// its axis, the input read at the element's index with the axis at `i`; the
/// value the accumulator starts at where the axis has no element.
/// The convolution `operator` of `input` by `weight` plus `bias`, one
/// loop over the taps of each element's window: the weight's spatial
/// coordinates and then, but for DEPTHWISE_CONV2D, its input channel, in the
/// order the weight holds them, so the tap `t` of the output channel `oc`
/// is the weight's element `oc * taps + t` (DEPTHWISE_CONV2D's
/// `t * C * M + oc`). Each spatial coordinate is read on the padded input,
/// where no coordinate is below 0: a convolution's is the window's start plus
/// the tap's reach, of the input from the padding before it; a transposed
/// one's is moved by an origin, a multiple of the stride at least the reach
/// of the window and the padding before the input, and is of the input on a
/// multiple of the stride from the origin.
fn convolution<'m>(
    op: &'m TensorOp,
    operator: Operator,
    [(read, input), (weights, weight), (biases, bias)]: [(&'m str, &Value<'_>); 3],
    size: usize,
    constants: &Constants,
) -> Result<Lowered<'m>, String> {
    let shape = op.shape.as_slice();
    let rank = shape.len();
    let axes = rank - 2;
    let window = ConvWindow::of(op, operator);
    let (transposed, depthwise) = (
        operator == Operator::TransposeConv2d,
        operator == Operator::DepthwiseConv2d,
    );
    let extents = |values: &[i32], name: &str| -> Result<Vec<usize>, String> {
        values
            .iter()
            .map(|&value| {
                usize::try_from(value)
                    .map_err(|_| format!("{name} of <sce:op output=\"{}\"> is below 0", op.output))
            })
            .collect()
    };
    let stride = extents(&window.stride, "stride")?;
    let dilation = if transposed {
        vec![1; axes]
    } else {
        extents(&window.dilation, "dilation")?
    };
    let pad: Vec<i64> = window.pad.iter().map(|&value| i64::from(value)).collect();
    let accumulator = match input.dtype {
        DType::I8 => "i32",
        DType::I16 => "i64",
        other => return Err(format!("{} reads no {}", operator.name(), other.name())),
    };
    let (n, channels) = (input.shape[0], input.shape[rank - 1]);
    let kernel = if depthwise {
        &weight.shape[..axes]
    } else {
        &weight.shape[1..=axes]
    };
    let multiplier = if depthwise { weight.shape[rank - 1] } else { 1 };
    let out_channels = shape[rank - 1];
    let per_tap = if depthwise { 1 } else { channels };
    let taps = kernel.iter().product::<usize>() * per_tap;
    let input_strides = strides(input.shape);
    let mut batch = vec![Dimension {
        stride: strides(shape)[0],
        extent: n,
        step: input_strides[0],
    }];
    if depthwise {
        batch.push(Dimension {
            stride: multiplier,
            extent: channels,
            step: 1,
        });
    }
    let mut at = offset(size, batch, &[]);
    let wide = |value: usize| i64::try_from(value).map_err(|_| "an extent outside i64".to_string());
    // The coordinates of the spatial dimensions, CONV3D's depth first.
    const NAMES: [&str; 3] = ["d", "y", "x"];
    let mut reaches = Vec::with_capacity(axes);
    let mut origins = Vec::with_capacity(axes);
    for axis in 0..axes {
        let name = NAMES[NAMES.len() - axes + axis];
        let (extent, k) = (input.shape[axis + 1], kernel[axis]);
        let (before, after) = (pad[2 * axis], pad[2 * axis + 1]);
        let s = stride[axis];
        let start = (shape[axis + 1] > 1).then(|| Part {
            step: if transposed { 1 } else { s },
            ..coordinate(shape, size, axis + 1)
        });
        let divisor = kernel[axis + 1..].iter().product::<usize>() * per_tap;
        let tap = (k > 1).then_some(Part {
            variable: "t",
            divisor,
            modulus: (divisor * k < taps).then_some(k),
            step: dilation[axis],
            reversed: false,
        });
        let mut reach = if transposed {
            // The origin: the least multiple of the stride that is at least
            // the window's reach past the padding before the input.
            let reach = (before + wide(k)? - 1).max(0);
            let origin = (reach + wide(s)? - 1) / wide(s)? * wide(s)?;
            let shift = origin - before;
            let (least, most) = (shift - (wide(k)? - 1), wide(shape[axis + 1])? - 1 + shift);
            let end = origin + wide(extent * s)?;
            origins.push((origin, s));
            Reach {
                name,
                start,
                shift: shift as usize,
                tap,
                descending: true,
                least: (least < origin).then_some(origin as usize),
                below: (most >= end).then_some(end as usize),
                every: (s > 1).then_some(s),
                guarded: false,
            }
        } else {
            origins.push((before, 1));
            Reach {
                name,
                start,
                shift: 0,
                tap,
                descending: false,
                least: (before > 0).then_some(before as usize),
                below: (after > 0).then_some(before as usize + extent),
                every: None,
                guarded: false,
            }
        };
        reach.guarded = reach.least.is_some() || reach.below.is_some() || reach.every.is_some();
        at.parts.push(Part {
            variable: name,
            divisor: reach.every.unwrap_or(1),
            modulus: None,
            step: input_strides[axis + 1],
            reversed: false,
        });
        reaches.push(reach);
    }
    if !depthwise && channels > 1 {
        at.parts.push(Part {
            variable: "t",
            divisor: 1,
            modulus: (channels < taps).then_some(channels),
            step: 1,
            reversed: false,
        });
    }
    let base = signed_offset(
        origins
            .iter()
            .zip(&input_strides[1..=axes])
            .map(|(&(origin, every), &step)| (-(origin / every as i64), step)),
    )?;
    let weight_at = if depthwise {
        offset(
            size,
            vec![Dimension {
                stride: 1,
                extent: out_channels,
                step: 1,
            }],
            &[("t", out_channels)],
        )
    } else {
        offset(
            size,
            vec![Dimension {
                stride: 1,
                extent: out_channels,
                step: taps,
            }],
            &[("t", 1)],
        )
    };
    let bias_at = offset(
        size,
        if bias.shape[0] == 1 {
            Vec::new()
        } else {
            vec![Dimension {
                stride: 1,
                extent: out_channels,
                step: 1,
            }]
        },
        &[],
    );
    let reads_offset = at.reads_offset
        || weight_at.reads_offset
        || bias_at.reads_offset
        || reaches.iter().any(|reach| reach.start.is_some());
    Ok((
        Compute::Conv {
            conv: Box::new(Conv {
                input: Operand {
                    read: input.read_from(&at, base),
                    zero_point: scalar(constants, op, "input_zp")?,
                },
                weight: Operand {
                    read: weight.read(&weight_at),
                    zero_point: scalar(constants, op, "weight_zp")?,
                },
                bias: bias.read(&bias_at),
                guarded: reaches.iter().any(|reach| reach.guarded),
                reaches,
                taps,
                accumulator,
            }),
            reads_offset,
        },
        BTreeSet::from([read, weights, biases]),
    ))
}

/// RESIZE of `input`, `[N,IH,IW,C]`, into the output, `[N,OH,OW,C]`: each
/// spatial coordinate sampled at `at * scale_d + offset` in units of
/// `1 / scale_n` of the input's, moved past 0 by a unit so a quotient is
/// one past the coordinate at or before the position (the specification's
/// `iy + 1`) and a remainder the distance past it (`dy`); for
/// NEAREST_NEIGHBOR by half a unit more, so the quotient is one past the
/// nearest coordinate, which is held to the input's.
fn resize<'m>(
    op: &'m TensorOp,
    (read, input): (&'m str, &Value<'_>),
    size: usize,
    constants: &Constants,
) -> Result<Lowered<'m>, String> {
    let shape = op.shape.as_slice();
    let scale = constant_of(constants, op, value_named(op, "scale"))?.values();
    let offsets = constant_of(constants, op, value_named(op, "offset"))?.values();
    let mode = resize_mode_of(op);
    let nearest = mode == ResizeMode::NearestNeighbor;
    let whole = |value: i64| {
        usize::try_from(value).map_err(|_| {
            format!(
                "a sample of <sce:op output=\"{}\"> is below 0, which its check refuses",
                op.output
            )
        })
    };
    let wide = |value: usize| i64::try_from(value).map_err(|_| "an extent outside i64".to_string());
    let sample = |name: &'static str, axis: usize, unit: i64, step: i64, moved: i64| {
        let add = moved + unit + if nearest { unit / 2 } else { 0 };
        let (extent, input_last) = (shape[axis], input.shape[axis] - 1);
        let (least, most) = (add / unit, ((wide(extent)? - 1) * step + add) / unit);
        // NEAREST_NEIGHBOR's coordinate is one below the quotient, BILINEAR's
        // coordinate after the position the quotient.
        let past = if nearest { most - 1 } else { most };
        Ok::<Sample, String>(Sample {
            name,
            start: if extent > 1 {
                Some(Part {
                    step: whole(step)?,
                    ..coordinate(shape, size, axis)
                })
            } else {
                None
            },
            add: whole(add)?,
            unit: whole(unit)?,
            lift: least == 0,
            cap: (past > wide(input_last)?).then_some(input_last),
        })
    };
    let rows = sample("y", 1, scale[0], scale[1], offsets[0])?;
    let columns = sample("x", 2, scale[2], scale[3], offsets[1])?;
    let input_strides = strides(input.shape);
    let dimensions = || {
        vec![
            Dimension {
                stride: strides(shape)[0],
                extent: shape[0],
                step: input_strides[0],
            },
            Dimension {
                stride: 1,
                extent: shape[3],
                step: 1,
            },
        ]
    };
    let at = |row: &'static str, column: &'static str| {
        offset(
            size,
            dimensions(),
            &[(row, input_strides[1]), (column, input_strides[2])],
        )
    };
    let corner = at("y", "x");
    let reads_offset = corner.reads_offset || rows.start.is_some() || columns.start.is_some();
    let read_at = if nearest {
        ResizeRead::Nearest {
            input: input.read(&corner),
        }
    } else {
        ResizeRead::Bilinear {
            corners: [("y0", "x0"), ("y0", "x1"), ("y1", "x0"), ("y1", "x1")]
                .into_iter()
                .map(|(row, column)| input.read(&at(row, column)))
                .collect(),
            accumulator: match input.dtype {
                DType::I8 => "i32",
                DType::I16 => "i64",
                other => return Err(format!("RESIZE reads no {}", other.name())),
            },
        }
    };
    Ok((
        Compute::Resize {
            resize: Box::new(Resize {
                rows,
                columns,
                read: read_at,
            }),
            reads_offset,
        },
        BTreeSet::from([read]),
    ))
}

fn reduce<'m>(
    op: &'m TensorOp,
    operator: Operator,
    (read, input): (&'m str, &Value<'m>),
    size: usize,
) -> Result<Lowered<'m>, String> {
    let reduction =
        Reduction::of(operator).ok_or_else(|| format!("{} is no reduction", operator.name()))?;
    let along = usize::try_from(axis(op))
        .ok()
        .filter(|&along| along < input.shape.len())
        .ok_or_else(|| format!("{}'s axis is no dimension of its input", operator.name()))?;
    let initial = reduction.initial(input.dtype);
    let length = input.shape[along];
    if length == 0 {
        return Ok((Compute::Fill { value: initial }, BTreeSet::new()));
    }
    let shape = op.shape.as_slice();
    let input_strides = strides(input.shape);
    let at = offset(
        size,
        shape
            .iter()
            .zip(strides(shape))
            .zip(&input_strides)
            .map(|((&extent, stride), &step)| Dimension {
                stride,
                extent,
                step,
            })
            .collect(),
        &[("i", input_strides[along])],
    );
    Ok((
        Compute::Reduce {
            fold: Fold::of(reduction),
            input: input.read(&at),
            length,
            initial,
            reads_offset: at.reads_offset,
        },
        BTreeSet::from([read]),
    ))
}

/// An elementwise operator: each element what its operation computes of the
/// elements of its inputs, each input read at the offset its broadcast to the
/// value's shape gives (`apply_broadcast`).
fn lower_elementwise<'m>(
    op: &'m TensorOp,
    operator: Operator,
    values: &Values<'m>,
    constants: &Constants,
    size: usize,
) -> Result<Lowered<'m>, String> {
    let shape = op.shape.as_slice();
    let mut arguments = Vec::new();
    let mut reads = BTreeSet::new();
    let mut reads_offset = false;
    for input in operator.arguments() {
        if input.role != Role::Input {
            continue;
        }
        let (read, value) = argument(op, values, input.name);
        let at = broadcast(shape, value.shape, size);
        reads_offset |= at.reads_offset;
        arguments.push(value.read(&at));
        reads.insert(read);
    }
    let (_, input1) = argument(op, values, "input1");
    let in_t = input1.dtype;
    let operation = match operator {
        Operator::Add => Operation::Add,
        Operator::Sub => Operation::Sub,
        Operator::Maximum => Operation::Maximum,
        Operator::Minimum => Operation::Minimum,
        Operator::BitwiseAnd => Operation::BitwiseAnd,
        Operator::BitwiseOr => Operation::BitwiseOr,
        Operator::BitwiseXor => Operation::BitwiseXor,
        Operator::LogicalAnd => Operation::LogicalAnd,
        Operator::LogicalOr => Operation::LogicalOr,
        Operator::LogicalXor => Operation::LogicalXor,
        Operator::Intdiv => Operation::Intdiv,
        Operator::Mul => {
            // The check proved the shift 0 unless the product is of i32_t.
            let shift = scalar(constants, op, "shift")?;
            let wide = in_t == DType::I32;
            Operation::Mul {
                scale: (wide && shift > 0).then(|| Scale::of(shift)),
                wraps: wide && shift == 0,
            }
        }
        Operator::ArithmeticRightShift => Operation::ArithmeticRightShift {
            round: boolean(op, "round"),
        },
        Operator::LogicalLeftShift => Operation::LogicalLeftShift,
        Operator::LogicalRightShift => Operation::LogicalRightShift,
        Operator::Equal => Operation::Equal,
        Operator::Greater => Operation::Greater,
        Operator::GreaterEqual => Operation::GreaterEqual,
        Operator::Abs => Operation::Abs,
        Operator::BitwiseNot => Operation::BitwiseNot,
        Operator::Clz => Operation::Clz,
        Operator::LogicalNot => Operation::LogicalNot,
        Operator::Negate => Operation::Negate {
            input_zp: scalar(constants, op, "input1_zp")?,
            output_zp: scalar(constants, op, "output_zp")?,
            least: in_t.minimum_s(),
            most: in_t.maximum_s(),
        },
        Operator::Select => Operation::Select,
        other => return Err(format!("{} is no elementwise operator", other.name())),
    };
    Ok((
        Compute::Elementwise {
            operation,
            arguments,
            reads_offset,
        },
        reads,
    ))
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
        return Ok((Compute::Fill { value: 0 }, BTreeSet::new()));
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
        &[("c", a_strides[a.shape.len() - 1])],
    );
    let b_at = offset(
        size,
        along(b.shape, 0, b_strides[b.shape.len() - 1]),
        &[("c", b_strides[b.shape.len() - 2])],
    );
    Ok((
        Compute::Matmul {
            first: Operand {
                read: a.read(&a_at),
                zero_point: scalar(constants, op, "A_zp")?,
            },
            second: Operand {
                read: b.read(&b_at),
                zero_point: scalar(constants, op, "B_zp")?,
            },
            inner,
            accumulator,
            reads_offset: a_at.reads_offset || b_at.reads_offset,
        },
        BTreeSet::from([first, second]),
    ))
}

/// RESCALE's output element for the scaled `result`, computed here where no
/// element is read ([`RescaleOutput`]).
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

/// RESCALE ([`Rescale`]): each element less the input's zero point, scaled
/// by its channel's multiplier and shift with its rounding, plus the output's
/// zero point and clipped to the output's type.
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
        return Ok((
            Compute::Fill {
                value: rescaled_constant(0, out_t, output_zp, output_unsigned),
            },
            BTreeSet::new(),
        ));
    }
    let mask = if boolean(op, "input_unsigned") {
        match in_t {
            DType::I8 | DType::I16 => Some(zero_extend(-1, in_t.width())),
            other => return Err(format!("RESCALE reads no {} unsigned", other.name())),
        }
    } else {
        None
    };
    let input_zp = if mask.is_some() {
        zero_extend(input_zp, in_t.width())
    } else {
        input_zp
    };
    let (multiplier, shift, round, below) = (
        PerChannel::of(multiplier),
        PerChannel::of(shift),
        PerChannel::of(&up),
        PerChannel::of(&down),
    );
    let per_channel = [&multiplier, &shift, &round, &below]
        .into_iter()
        .any(|values| values.one.is_none());
    let channels = multiplier.each.len();
    let output = if output_unsigned {
        RescaleOutput::Unsigned {
            zero_point: zero_extend(output_zp, out_t.width()),
            low_bits: zero_extend(-1, 32),
            most: out_t.maximum_u(),
        }
    } else {
        RescaleOutput::Signed {
            zero_point: output_zp,
            least: out_t.minimum_s(),
            most: out_t.maximum_s(),
            // The sum is proved to be a value of i32_t, so clipping it to
            // i32_t leaves it.
            clip: out_t != DType::I32,
        }
    };
    let at = same(&op.shape, size);
    Ok((
        Compute::Rescale {
            rescale: Box::new(Rescale {
                input: input.read(&at),
                mask,
                input_zp,
                per_channel,
                channels: (per_channel && channels != size).then_some(channels),
                multiplier,
                shift,
                round_below: (round != below).then_some(below),
                round,
                output,
            }),
            reads_offset: at.reads_offset || per_channel,
        },
        BTreeSet::from([read]),
    ))
}

impl Unit {
    /// The unit of `model` in `language`, whose constants are `constants`.
    pub(crate) fn lower(
        model: &TensorGraphModel,
        constants: &Constants,
        language: Language,
    ) -> Result<Unit, String> {
        let names = Names::of(model, language)?;
        let mut values: Values<'_> = BTreeMap::new();
        for port in &model.inputs {
            values.insert(
                port.name.as_str(),
                Value {
                    dtype: dtype_of(&port.dtype),
                    shape: &port.shape,
                    source: Source {
                        ident: names.locals[&port.name].clone(),
                        held_as: "parameter",
                    },
                },
            );
        }
        for op in &model.ops {
            let source = match names.constants.get(&op.output) {
                Some(spelled) => Source {
                    ident: spelled.clone(),
                    held_as: "constant",
                },
                None => Source {
                    ident: names.locals[&op.output].clone(),
                    held_as: "local",
                },
            };
            values.insert(
                op.output.as_str(),
                Value {
                    dtype: dtype_of(&op.dtype),
                    shape: &op.shape,
                    source,
                },
            );
        }

        // The entry: each input with an element held to its domain there.
        let mut live: BTreeSet<&str> = model
            .outputs
            .iter()
            .map(|port| port.name.as_str())
            .collect();
        let mut bounds = Vec::new();
        let mut params = Vec::new();
        for port in &model.inputs {
            let dtype = dtype_of(&port.dtype);
            let elements = checked_elements(port);
            let whole = held_in(dtype);
            let check = if !elements.iter().any(Option::is_some) {
                None
            } else if let Some(interval) = uniform(&elements) {
                Some(Check::Each {
                    least: interval.least,
                    most: interval.most,
                    least_narrows: interval.least != whole.least,
                    most_narrows: interval.most != whole.most,
                })
            } else {
                let (least, most) = &names.bounds[&port.name];
                for (spelled, end) in [(least, "least"), (most, "most")] {
                    bounds.push(Table {
                        ident: spelled.clone(),
                        held: held(dtype),
                        size: elements.len(),
                        values: elements
                            .iter()
                            .map(|element| {
                                let interval = element.unwrap_or(whole);
                                if end == "least" {
                                    interval.least
                                } else {
                                    interval.most
                                }
                            })
                            .collect(),
                        doc: format!(
                            "The {end} value of each element of the input `{}`.",
                            port.name
                        ),
                    });
                }
                Some(Check::Table {
                    least_ident: least.clone(),
                    most_ident: most.clone(),
                })
            };
            if check.is_some() {
                live.insert(port.name.as_str());
            }
            params.push(Param {
                name: port.name.clone(),
                ident: names.locals[&port.name].clone(),
                held: held(dtype),
                size: size_of(&port.shape)?,
                dtype: port.dtype.clone(),
                shape: format!("{:?}", port.shape),
                check,
            });
        }

        // Each operator whose value a graph output reads, from the last; a
        // CONST is a constant of the unit.
        let mut steps = Vec::new();
        let mut held_constants = Vec::new();
        for op in model.ops.iter().rev() {
            if !live.contains(op.output.as_str()) {
                continue;
            }
            let value = &values[op.output.as_str()];
            let size = size_of(&op.shape)?;
            let operator = operator_of(&op.operator);
            if operator == Operator::Const {
                held_constants.push(Table {
                    ident: value.source.ident.clone(),
                    held: held(value.dtype),
                    size,
                    values: constant_of(constants, op, &op.output)?.values().to_vec(),
                    doc: format!("The CONST `{}`.", op.output),
                });
                continue;
            }
            let (compute, reads) = lower(op, operator, &values, constants)?;
            live.extend(reads);
            steps.push(Step {
                name: op.output.clone(),
                ident: value.source.ident.clone(),
                operator: operator.name(),
                held: held(value.dtype),
                size,
                compute,
            });
        }
        steps.reverse();
        held_constants.reverse();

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
                let value = &values[port.name.as_str()];
                Ok(Field {
                    name: port.name.clone(),
                    ident: names.fields[&port.name].clone(),
                    held: held(value.dtype),
                    size: size_of(&port.shape)?,
                    dtype: port.dtype.clone(),
                    shape: format!("{:?}", port.shape),
                    value: value.source.clone(),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Unit {
            graph: model.name.clone(),
            function: names.function,
            outputs_type: names.outputs,
            fails: checks_its_domain(model),
            params,
            bounds,
            constants: held_constants,
            steps,
            fields,
            unread,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::forge::model::ForgeDocument;

    /// The graph of every operator of the first set the numerical harness
    /// holds to its oracle, and the constants its check built.
    fn mlp() -> (TensorGraphModel, Constants) {
        graph("tensor_graph_mlp")
    }

    /// The graph `name` of the numerical harness, and the constants its check
    /// built.
    fn graph(name: &str) -> (TensorGraphModel, Constants) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources");
        let text = std::fs::read_to_string(dir.join(format!("{name}.scxml"))).expect("reads");
        graph_of(name, &text)
    }

    /// The graph `name` the document `text` writes, and the constants its
    /// check built.
    fn graph_of(name: &str, text: &str) -> (TensorGraphModel, Constants) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources");
        let label = format!("{name}.scxml");
        let parsed = crate::forge::parser::parse_forge_with_imports(
            text,
            crate::DocumentLabel {
                identifier: name,
                diagnostic_label: &label,
            },
        )
        .unwrap_or_else(|e| panic!("the graph is read: {e:?}"))
        .expect("a forge document");
        let constants = super::super::checked(&parsed, &dir, &label)
            .unwrap_or_else(|e| panic!("the graph is admitted: {e:?}"))
            .expect("a tensor graph");
        let ForgeDocument::TensorGraph(model) = parsed.document else {
            panic!("a tensor graph document");
        };
        (model, constants)
    }

    /// `value` without the names a lane spells.
    fn without_names(mut value: serde_json::Value) -> serde_json::Value {
        match &mut value {
            serde_json::Value::Object(map) => {
                map.retain(|key, _| key != "ident" && !key.ends_with("_ident"));
                for entry in map.values_mut() {
                    *entry = without_names(entry.take());
                }
            }
            serde_json::Value::Array(items) => {
                for item in items.iter_mut() {
                    *item = without_names(item.take());
                }
            }
            _ => {}
        }
        value
    }

    /// What a unit computes, apart from its names.
    fn computed(unit: &Unit) -> serde_json::Value {
        without_names(serde_json::json!({
            "fails": unit.fails,
            "params": unit.params,
            "bounds": unit.bounds,
            "constants": unit.constants,
            "steps": unit.steps,
            "fields": unit.fields,
        }))
    }

    /// The lowering is one for every lane: what each step of the unit
    /// computes, its checks and its constants are the same in every language,
    /// and only the names differ.
    #[test]
    fn every_lane_prints_one_lowering() {
        for (model, constants) in [
            mlp(),
            graph("tensor_graph_elementwise"),
            graph("tensor_graph_reduce_cast"),
            graph("tensor_graph_table"),
            graph("tensor_graph_layout"),
            graph("tensor_graph_shape"),
            graph("tensor_graph_gather"),
            graph("tensor_graph_pool"),
            graph("tensor_graph_conv"),
            graph("tensor_graph_resize"),
        ] {
            let rust = Unit::lower(&model, &constants, Language::Rust).expect("Rust lowers it");
            for &language in Language::ALL {
                let unit = Unit::lower(&model, &constants, language)
                    .unwrap_or_else(|why| panic!("{language:?} lowers it: {why}"));
                assert_eq!(computed(&unit), computed(&rust), "{language:?}");
            }
        }
    }

    /// An elementwise step names its operation and reads each input at its
    /// broadcast: MUL's shift is decided once, a product of `i32_t` truncated
    /// at shift 0 and shifted with rounding above it, a shift of 63 split so
    /// the sum stays within 64 bits, and a product of `i8_t` neither; and
    /// NEGATE's zero points and clip are its constants.
    #[test]
    fn an_elementwise_step_decides_its_operation_once() {
        let (model, constants) = graph("tensor_graph_elementwise");
        let unit = Unit::lower(&model, &constants, Language::Rust).expect("lowers");
        let operation = |name: &str| {
            let step = unit
                .steps
                .iter()
                .find(|step| step.name == name)
                .unwrap_or_else(|| panic!("a step {name}"));
            let Compute::Elementwise {
                operation,
                arguments,
                ..
            } = &step.compute
            else {
                panic!("{name} is elementwise: {:?}", step.compute);
            };
            (operation.clone(), arguments.len())
        };
        assert_eq!(
            operation("scaled"),
            (
                Operation::Mul {
                    scale: Some(Scale {
                        pre: 0,
                        round: 4,
                        shift: 3
                    }),
                    wraps: false
                },
                2
            )
        );
        assert_eq!(
            operation("top"),
            (
                Operation::Mul {
                    scale: Some(Scale {
                        pre: 1,
                        round: 1 << 61,
                        shift: 62
                    }),
                    wraps: false
                },
                2
            )
        );
        assert_eq!(
            operation("wrapped"),
            (
                Operation::Mul {
                    scale: None,
                    wraps: true
                },
                2
            )
        );
        assert_eq!(
            operation("square"),
            (
                Operation::Mul {
                    scale: None,
                    wraps: false
                },
                2
            )
        );
        assert_eq!(
            operation("negated"),
            (
                Operation::Negate {
                    input_zp: 3,
                    output_zp: -2,
                    least: -128,
                    most: 127
                },
                1
            )
        );
        assert_eq!(
            operation("rounded"),
            (Operation::ArithmeticRightShift { round: true }, 2)
        );
        assert_eq!(operation("picked"), (Operation::Select, 3));
        assert_eq!(operation("not_p"), (Operation::LogicalNot, 1));
        let step = unit
            .steps
            .iter()
            .find(|step| step.name == "masked")
            .expect("a step masked");
        let json = serde_json::to_value(&step.compute).expect("serializes");
        assert_eq!(json["kind"], "elementwise");
        assert_eq!(json["operation"]["name"], "bitwise-and");
        // The mask of one element is read at offset 0 for every element.
        assert_eq!(json["arguments"][1]["offset"], serde_json::json!([]));
    }

    /// A reduction reads its input at the element's index with the reduced
    /// axis at `i` and folds from the value its type starts at, the value
    /// itself where the axis has no element; CAST decides its conversion once
    /// from its pair of types and `input_unsigned`, as an elementwise step of
    /// one argument.
    #[test]
    fn a_reduction_and_a_cast_decide_their_fold_and_conversion_once() {
        let (model, constants) = graph("tensor_graph_reduce_cast");
        let unit = Unit::lower(&model, &constants, Language::Rust).expect("lowers");
        let compute = |name: &str| {
            let step = unit
                .steps
                .iter()
                .find(|step| step.name == name)
                .unwrap_or_else(|| panic!("a step {name}"));
            serde_json::to_value(&step.compute).expect("serializes")
        };
        let part = |variable: &str, step: usize| serde_json::json!({ "variable": variable, "divisor": 1, "modulus": null, "step": step });
        let most = compute("most");
        assert_eq!(most["kind"], "reduce");
        assert_eq!(most["fold"], "max");
        assert_eq!(most["length"], 3);
        assert_eq!(most["initial"], -128);
        assert_eq!(
            most["input"]["offset"],
            serde_json::json!([part("o", 3), part("i", 1)])
        );
        let least = compute("least");
        assert_eq!(least["fold"], "min");
        assert_eq!(least["length"], 2);
        assert_eq!(least["initial"], 127);
        assert_eq!(
            least["input"]["offset"],
            serde_json::json!([part("o", 1), part("i", 3)])
        );
        assert_eq!(compute("total")["fold"], "sum");
        assert_eq!(compute("total")["initial"], 0);
        assert_eq!(compute("all_p")["fold"], "all");
        assert_eq!(compute("all_p")["initial"], 1);
        assert_eq!(compute("any_p")["fold"], "any");
        assert_eq!(compute("any_p")["initial"], 0);

        let conversion = |name: &str| {
            let computed = compute(name);
            assert_eq!(computed["kind"], "elementwise", "{name}");
            assert_eq!(computed["operation"]["name"], "cast", "{name}");
            computed["operation"]["conversion"].clone()
        };
        assert_eq!(conversion("narrow"), serde_json::json!({ "name": "wrap" }));
        assert_eq!(
            conversion("narrow16"),
            serde_json::json!({ "name": "wrap" })
        );
        assert_eq!(
            conversion("flags"),
            serde_json::json!({ "name": "to-bool" })
        );
        assert_eq!(conversion("widened"), serde_json::json!({ "name": "keep" }));
        assert_eq!(
            conversion("zero_extended"),
            serde_json::json!({ "name": "zero-extend", "mask": 255 })
        );
        assert_eq!(
            conversion("counted"),
            serde_json::json!({ "name": "from-bool" })
        );

        let (model, constants) = graph_of(
            "probe",
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="tensor-graph" name="probe" sce:tosa-profile="PRO-INT">
  <datamodel>
    <data id="e" sce:direction="in" sce:type="tensor" sce:dtype="i16_t" sce:shape="[2, 0]"/>
    <data id="top" sce:direction="out" sce:type="tensor" sce:dtype="i16_t" sce:shape="[2, 1]"/>
  </datamodel>
  <sce:op operator="REDUCE_MAX" output="top" dtype="i16_t" shape="[2, 1]" input="e" axis="1"/>
</scxml>"#,
        );
        let unit = Unit::lower(&model, &constants, Language::Rust).expect("lowers");
        let step = unit
            .steps
            .iter()
            .find(|step| step.name == "top")
            .expect("a step top");
        let json = serde_json::to_value(&step.compute).expect("serializes");
        assert_eq!(json, serde_json::json!({ "kind": "fill", "value": -32768 }));
    }

    /// TABLE reads its input at the element's own offset and its table at `t`,
    /// and an `i16_t` one the next entry at `u` too; the table, a CONST, is a
    /// constant of the unit.
    #[test]
    fn a_table_step_reads_its_entries_at_its_index() {
        let (model, constants) = graph("tensor_graph_table");
        let unit = Unit::lower(&model, &constants, Language::Rust).expect("lowers");
        let compute = |name: &str| {
            let step = unit
                .steps
                .iter()
                .find(|step| step.name == name)
                .unwrap_or_else(|| panic!("a step {name}"));
            serde_json::to_value(&step.compute).expect("serializes")
        };
        let at = |variable: &str| serde_json::json!([{ "variable": variable, "divisor": 1, "modulus": null, "step": 1 }]);
        let looked = compute("looked");
        assert_eq!(looked["kind"], "table");
        assert_eq!(looked["entry"]["offset"], at("t"));
        assert_eq!(looked["next"], serde_json::Value::Null);
        let interpolated = compute("interpolated");
        assert_eq!(interpolated["entry"]["offset"], at("t"));
        assert_eq!(interpolated["next"]["offset"], at("u"));
        assert_eq!(interpolated["next"]["held"], "i16");
        assert_eq!(
            unit.constants.len(),
            2,
            "both tables are constants of the unit"
        );
    }

    /// REVERSE reads its axis as a reversed term of its own, which no other
    /// dimension merges with, and TRANSPOSE reads each dimension at the
    /// input's stride of the dimension `perms` names, which merge where they
    /// stay contiguous.
    #[test]
    fn a_layout_step_reads_its_input_at_the_index_it_moves_to() {
        let (model, constants) = graph("tensor_graph_layout");
        let unit = Unit::lower(&model, &constants, Language::Rust).expect("lowers");
        let offset = |name: &str| {
            let step = unit
                .steps
                .iter()
                .find(|step| step.name == name)
                .unwrap_or_else(|| panic!("a step {name}"));
            let json = serde_json::to_value(&step.compute).expect("serializes");
            assert_eq!(json["kind"], "rearrange", "{name}");
            json["input"]["offset"].clone()
        };
        let part = |divisor: usize, modulus: Option<usize>, step: usize| serde_json::json!({ "variable": "o", "divisor": divisor, "modulus": modulus, "step": step });
        let reversed = |divisor: usize, modulus: usize, step: usize| {
            serde_json::json!({
                "variable": "o", "divisor": divisor, "modulus": modulus, "step": step,
                "reversed": true
            })
        };
        assert_eq!(
            offset("flipped"),
            serde_json::json!([part(3, None, 3), reversed(1, 3, 1)])
        );
        assert_eq!(
            offset("middle"),
            serde_json::json!([part(12, None, 12), part(1, Some(4), 1), reversed(4, 3, 4)])
        );
        // [2, 3] read as [3, 2]: the output's dimension 1 steps by the input's
        // 3, its dimension 0 by 1.
        assert_eq!(
            offset("swapped"),
            serde_json::json!([part(2, None, 1), part(1, Some(2), 3)])
        );
    }

    /// SLICE reads its input from the block's first element on, PAD reads it
    /// where every padded coordinate is of the input and moved back by the
    /// padding before it, and CONCAT picks the input whose coordinates along
    /// the axis hold the element's, each moved back by the inputs before it;
    /// no `shape_t` constant is printed.
    #[test]
    fn a_step_of_a_shape_reads_its_input_where_its_constants_place_it() {
        let (model, constants) = graph("tensor_graph_shape");
        let unit = Unit::lower(&model, &constants, Language::Rust).expect("lowers");
        let compute = |name: &str| {
            let step = unit
                .steps
                .iter()
                .find(|step| step.name == name)
                .unwrap_or_else(|| panic!("a step {name}"));
            serde_json::to_value(&step.compute).expect("serializes")
        };
        let part = |divisor: usize, modulus: Option<usize>, step: usize| serde_json::json!({ "variable": "o", "divisor": divisor, "modulus": modulus, "step": step });

        let sliced = compute("sliced");
        assert_eq!(sliced["kind"], "rearrange");
        assert_eq!(sliced["input"]["base"], 1);
        assert_eq!(
            sliced["input"]["offset"],
            serde_json::json!([part(2, None, 3), part(1, Some(2), 1)])
        );

        let padded = compute("padded");
        assert_eq!(padded["kind"], "pad");
        assert_eq!(padded["pad"], -7);
        assert_eq!(padded["input"]["base"], -3);
        assert_eq!(
            padded["within"],
            serde_json::json!([
                { "index": part(5, None, 1), "least": 1, "below": null },
                { "index": part(1, Some(5), 1), "least": null, "below": 3 },
            ])
        );

        let joined = compute("joined");
        assert_eq!(joined["kind"], "concat");
        assert_eq!(joined["along"], part(1, Some(8), 1));
        let pieces = joined["pieces"].as_array().expect("pieces");
        let bases: Vec<&serde_json::Value> =
            pieces.iter().map(|piece| &piece["input"]["base"]).collect();
        assert_eq!(
            bases,
            [
                &serde_json::Value::Null,
                &serde_json::json!(-3),
                &serde_json::json!(-5)
            ]
        );
        let belows: Vec<&serde_json::Value> = pieces.iter().map(|piece| &piece["below"]).collect();
        assert_eq!(
            belows,
            [
                &serde_json::json!(3),
                &serde_json::json!(5),
                &serde_json::Value::Null
            ]
        );

        assert_eq!(compute("tiled")["kind"], "rearrange");
        assert!(
            unit.constants.is_empty(),
            "no shape_t constant and no pad_const is printed: each is read where it is written"
        );
    }

    /// GATHER reads the row its index gives, the index read at `k`, beside
    /// the element's row among the index's and its channel; SCATTER reads
    /// the element of `values_in` and, over the rows `i` of its batch, the
    /// one whose index with its place among that index's rows is the
    /// element's row. Only the CONST of the indices is printed: `row_count`
    /// is read where the lowering is decided.
    #[test]
    fn a_step_of_a_gather_or_a_scatter_reads_the_row_its_index_gives() {
        let (model, constants) = graph("tensor_graph_gather");
        let unit = Unit::lower(&model, &constants, Language::Rust).expect("lowers");
        let compute = |name: &str| {
            let step = unit
                .steps
                .iter()
                .find(|step| step.name == name)
                .unwrap_or_else(|| panic!("a step {name}"));
            serde_json::to_value(&step.compute).expect("serializes")
        };
        let part = |variable: &str, divisor: usize, modulus: Option<usize>, step: usize| {
            serde_json::json!({
                "variable": variable, "divisor": divisor, "modulus": modulus, "step": step
            })
        };

        let gathered = compute("gathered");
        assert_eq!(gathered["kind"], "gather");
        assert_eq!(
            gathered["input"]["offset"],
            serde_json::json!([
                part("o", 12, None, 12),
                part("o", 1, Some(6), 1),
                part("k", 1, None, 3)
            ])
        );
        assert_eq!(
            gathered["index"]["offset"],
            serde_json::json!([part("o", 6, None, 1)])
        );

        let scattered = compute("scattered");
        assert_eq!(scattered["kind"], "scatter");
        assert_eq!(scattered["length"], 4);
        assert_eq!(scattered["row"], part("i", 1, Some(2), 1));
        assert_eq!(scattered["at"], part("o", 2, None, 1));
        assert_eq!(
            scattered["index"]["offset"],
            serde_json::json!([part("i", 2, None, 1)])
        );
        assert_eq!(
            scattered["input"]["offset"],
            serde_json::json!([part("o", 1, Some(2), 1), part("i", 1, None, 2)])
        );
        assert_eq!(compute("scattered_d")["row"], serde_json::Value::Null);

        let printed: Vec<&str> = unit
            .constants
            .iter()
            .map(|table| table.doc.as_str())
            .collect();
        assert_eq!(printed, ["The CONST `rows_at`."]);
    }

    /// A pooling step reads its input at the window's coordinates `y` and
    /// `x` of the padded input, moved back by the padding before it, and
    /// keeps a coordinate where it is of the input: the average's windows
    /// that hold 4, 6 and 9 of the input's elements each divide by their own
    /// number, picked by the window's place, and whole windows of 4 by one
    /// scale.
    #[test]
    fn a_resize_step_samples_its_rows_and_columns_on_the_input() {
        let (model, constants) = graph("tensor_graph_resize");
        let unit = Unit::lower(&model, &constants, Language::Rust).expect("lowers");
        let compute = |name: &str| {
            let step = unit
                .steps
                .iter()
                .find(|step| step.name == name)
                .unwrap_or_else(|| panic!("a step {name}"));
            serde_json::to_value(&step.compute).expect("serializes")
        };
        let part = |variable: &str, divisor: usize, modulus: Option<usize>, step: usize| {
            serde_json::json!({
                "variable": variable, "divisor": divisor, "modulus": modulus, "step": step
            })
        };
        let sample = |name: &str,
                      start: serde_json::Value,
                      add: usize,
                      numerator: usize,
                      lift: bool,
                      cap: Option<usize>| {
            serde_json::json!({
                "name": name, "start": start, "add": add, "unit": numerator, "lift": lift,
                "cap": cap
            })
        };

        // NEAREST_NEIGHBOR from 3 quarters of a row before the first: the
        // sample moved by a unit and a half, the row before the quotient
        // held at 0 where the quotient is 0.
        let near = compute("near");
        assert_eq!(near["kind"], "resize");
        let resize = &near["resize"];
        assert_eq!(
            resize["rows"],
            sample("y", part("o", 16, None, 2), 3, 4, true, None)
        );
        assert_eq!(
            resize["columns"],
            sample("x", part("o", 2, Some(8), 2), 5, 4, false, None)
        );
        assert_eq!(resize["read"]["kind"], "nearest");
        assert_eq!(
            resize["read"]["input"]["offset"],
            serde_json::json!([
                part("o", 1, Some(2), 1),
                part("y", 1, None, 8),
                part("x", 1, None, 2)
            ])
        );

        // BILINEAR: the sample moved by a unit, the row after the position
        // held at the input's last, and the four corners in order.
        let blend = compute("blend")["resize"].clone();
        assert_eq!(
            blend["rows"],
            sample("y", part("o", 12, None, 1), 2, 2, false, Some(2))
        );
        assert_eq!(blend["read"]["kind"], "bilinear");
        assert_eq!(blend["read"]["accumulator"], "i32");
        let corners: Vec<serde_json::Value> = blend["read"]["corners"]
            .as_array()
            .expect("corners")
            .iter()
            .map(|corner| corner["offset"].clone())
            .collect();
        assert_eq!(
            corners,
            [("y0", "x0"), ("y0", "x1"), ("y1", "x0"), ("y1", "x1")].map(|(row, column)| {
                serde_json::json!([
                    part("o", 1, Some(2), 1),
                    part(row, 1, None, 8),
                    part(column, 1, None, 2)
                ])
            })
        );

        // From a third of a unit before the first row and column: both
        // held at 0 and at the input's last.
        let shifted = compute("shifted")["resize"].clone();
        assert_eq!(shifted["rows"]["lift"], true);
        assert_eq!(shifted["columns"]["cap"], 3);

        // NEAREST_NEIGHBOR of i16_t with a unit of 1 along the rows: one
        // batch and one channel, read at the rows and columns alone.
        let shrunk = compute("shrunk")["resize"].clone();
        assert_eq!(
            shrunk["columns"],
            sample("x", part("o", 1, Some(3), 3), 4, 2, false, Some(3))
        );
        assert_eq!(
            shrunk["read"]["input"]["offset"],
            serde_json::json!([part("y", 1, None, 4), part("x", 1, None, 1)])
        );
    }

    #[test]
    fn a_convolution_step_sums_its_taps_where_they_are_of_the_input() {
        let (model, constants) = graph("tensor_graph_conv");
        let unit = Unit::lower(&model, &constants, Language::Rust).expect("lowers");
        let compute = |name: &str| {
            let step = unit
                .steps
                .iter()
                .find(|step| step.name == name)
                .unwrap_or_else(|| panic!("a step {name}"));
            serde_json::to_value(&step.compute).expect("serializes")
        };
        let part = |variable: &str, divisor: usize, modulus: Option<usize>, step: usize| {
            serde_json::json!({
                "variable": variable, "divisor": divisor, "modulus": modulus, "step": step
            })
        };

        // A CONV2D of 3 by 3 padded by 1 around: the tap `t` is the row of
        // the window by 6, its column by 2 and the input channel; a
        // coordinate is of the input from 1 to 4 of the padded input.
        let convolved = compute("convolved");
        assert_eq!(convolved["kind"], "conv");
        let conv = &convolved["conv"];
        assert_eq!(conv["taps"], 18);
        assert_eq!(conv["accumulator"], "i32");
        assert_eq!(conv["guarded"], true);
        assert_eq!(
            conv["input"]["read"]["offset"],
            serde_json::json!([
                part("y", 1, None, 8),
                part("x", 1, None, 2),
                part("t", 1, Some(2), 1)
            ])
        );
        assert_eq!(conv["input"]["read"]["base"], -10);
        assert_eq!(conv["input"]["zero_point"], 1);
        assert_eq!(conv["weight"]["zero_point"], -1);
        assert_eq!(
            conv["weight"]["read"]["offset"],
            serde_json::json!([part("o", 1, Some(3), 18), part("t", 1, None, 1)])
        );
        assert_eq!(
            conv["bias"]["offset"],
            serde_json::json!([part("o", 1, Some(3), 1)])
        );
        assert_eq!(
            conv["reaches"][0],
            serde_json::json!({
                "name": "y", "start": part("o", 12, None, 1), "shift": 0,
                "tap": part("t", 6, None, 1), "descending": false,
                "least": 1, "below": 5, "every": null, "guarded": true
            })
        );
        assert_eq!(conv["reaches"][1]["start"], part("o", 3, Some(4), 1));
        assert_eq!(conv["reaches"][1]["tap"], part("t", 2, Some(3), 1));

        // By a stride of 2 with the taps 2 apart, padded before the input
        // alone: no coordinate reaches past the input's end.
        let strided = compute("strided")["conv"].clone();
        assert_eq!(strided["reaches"][0]["start"], part("o", 4, None, 2));
        assert_eq!(strided["reaches"][0]["tap"], part("t", 4, None, 2));
        assert_eq!(strided["reaches"][0]["below"], serde_json::Value::Null);
        assert_eq!(strided["bias"]["offset"], serde_json::json!([]));

        // DEPTHWISE_CONV2D: the input channel is the output's by the
        // multiplier 2, the tap the window's place alone.
        let depthwise = compute("depthwise")["conv"].clone();
        assert_eq!(depthwise["taps"], 9);
        assert_eq!(
            depthwise["input"]["read"]["offset"],
            serde_json::json!([
                part("o", 2, Some(2), 1),
                part("y", 1, None, 8),
                part("x", 1, None, 2)
            ])
        );
        assert_eq!(
            depthwise["weight"]["read"]["offset"],
            serde_json::json!([part("o", 1, Some(4), 1), part("t", 1, None, 4)])
        );

        // TRANSPOSE_CONV2D by a stride of 2 with an out_pad of -1: the origin
        // is 2, so a coordinate is the output's plus 3 less the tap's, of the
        // input from 2 below 10 on every second one.
        let spread = compute("spread")["conv"].clone();
        assert_eq!(
            spread["reaches"][0],
            serde_json::json!({
                "name": "y", "start": part("o", 16, None, 1), "shift": 3,
                "tap": part("t", 6, None, 1), "descending": true,
                "least": 2, "below": 10, "every": 2, "guarded": true
            })
        );
        assert_eq!(
            spread["input"]["read"]["offset"],
            serde_json::json!([
                part("y", 2, None, 8),
                part("x", 2, None, 2),
                part("t", 1, Some(2), 1)
            ])
        );
        assert_eq!(spread["input"]["read"]["base"], -10);

        // CONV3D: the depth is `d`, padded before the input; the rows after.
        let volume = compute("volume")["conv"].clone();
        let names: Vec<&str> = volume["reaches"]
            .as_array()
            .expect("reaches")
            .iter()
            .map(|reach| reach["name"].as_str().expect("a name"))
            .collect();
        assert_eq!(names, ["d", "y", "x"]);
        assert_eq!(volume["reaches"][0]["least"], 1);
        assert_eq!(volume["reaches"][0]["below"], serde_json::Value::Null);
        assert_eq!(volume["reaches"][1]["least"], serde_json::Value::Null);
        assert_eq!(volume["reaches"][1]["below"], 3);
        assert_eq!(volume["reaches"][2]["guarded"], false);
    }

    #[test]
    fn a_pooling_step_reads_its_window_and_divides_by_what_it_holds() {
        let (model, constants) = graph("tensor_graph_pool");
        let unit = Unit::lower(&model, &constants, Language::Rust).expect("lowers");
        let compute = |name: &str| {
            let step = unit
                .steps
                .iter()
                .find(|step| step.name == name)
                .unwrap_or_else(|| panic!("a step {name}"));
            serde_json::to_value(&step.compute).expect("serializes")
        };
        let part = |variable: &str, divisor: usize, modulus: Option<usize>, step: usize| {
            serde_json::json!({
                "variable": variable, "divisor": divisor, "modulus": modulus, "step": step
            })
        };
        let span = |start: serde_json::Value,
                    kernel: usize,
                    least: Option<usize>,
                    below: Option<usize>| {
            serde_json::json!({
                "start": start, "kernel": kernel, "least": least, "below": below
            })
        };

        let averaged = compute("averaged");
        assert_eq!(averaged["kind"], "pool");
        let pool = &averaged["pool"];
        assert_eq!(
            pool["input"]["offset"],
            serde_json::json!([
                part("o", 1, Some(2), 1),
                part("y", 1, None, 10),
                part("x", 1, None, 2)
            ])
        );
        assert_eq!(pool["input"]["base"], -12);
        assert_eq!(
            pool["rows"],
            span(part("o", 6, None, 2), 3, Some(1), Some(6))
        );
        assert_eq!(
            pool["columns"],
            span(part("o", 2, Some(3), 2), 3, Some(1), Some(6))
        );
        let fold = &pool["fold"];
        assert_eq!(fold["kind"], "average");
        assert_eq!(fold["input_zp"], 3);
        assert_eq!(fold["output_zp"], -2);
        assert_eq!(
            fold["shift"]["each"],
            serde_json::json!([32, 33, 32, 33, 34, 33, 32, 33, 32])
        );
        assert_eq!(fold["multiplier"]["each"][4], 1_908_874_355_i64);
        assert_eq!(fold["round"]["each"][4], 1_i64 << 33);
        assert_eq!(fold["position"], part("o", 2, None, 1));

        let greatest = compute("greatest")["pool"].clone();
        assert_eq!(greatest["input"]["base"], serde_json::Value::Null);
        assert_eq!(
            greatest["rows"],
            span(part("o", 10, None, 1), 2, None, Some(5))
        );
        assert_eq!(
            greatest["columns"],
            span(part("o", 2, Some(5), 1), 2, None, Some(5))
        );
        assert_eq!(
            greatest["fold"],
            serde_json::json!({ "kind": "max", "least": -128 })
        );

        let whole = compute("averaged_b")["pool"].clone();
        assert_eq!(
            whole["input"]["offset"],
            serde_json::json!([
                part("o", 4, None, 16),
                part("y", 1, None, 4),
                part("x", 1, None, 1)
            ])
        );
        assert_eq!(whole["rows"], span(part("o", 2, Some(2), 2), 2, None, None));
        assert_eq!(whole["fold"]["multiplier"]["one"], 1_073_741_825_i64);
        assert_eq!(whole["fold"]["shift"]["one"], 32);
        assert_eq!(whole["fold"]["position"], serde_json::Value::Null);
    }

    /// The lowering of the harness's graph decides each rule of the integer
    /// profile once: the per-channel DOUBLE_ROUND scale rounds by the value's
    /// sign past a shift of 31, the unsigned output clips its low 32 bits read
    /// unsigned to 255, and each input is checked to its domain.
    #[test]
    fn the_lowering_decides_the_profiles_arithmetic() {
        let (model, constants) = mlp();
        let unit = Unit::lower(&model, &constants, Language::Rust).expect("lowers");
        let step = |name: &str| {
            unit.steps
                .iter()
                .find(|step| step.name == name)
                .unwrap_or_else(|| panic!("the step {name}"))
        };
        let Compute::Rescale { rescale, .. } = &step("q1").compute else {
            panic!("q1 is a RESCALE");
        };
        assert!(rescale.per_channel);
        assert_eq!(rescale.channels, None, "q1 has a channel per element");
        assert_eq!(rescale.shift.each, [31_i64, 36, 33]);
        assert_eq!(
            rescale.round.each,
            [
                1_i64 << 30,
                (1_i64 << 35) + (1 << 30),
                (1_i64 << 32) + (1 << 30)
            ]
        );
        assert_eq!(
            rescale.round_below.as_ref().map(|below| below.each.clone()),
            Some(vec![
                1_i64 << 30,
                (1_i64 << 35) - (1 << 30),
                (1_i64 << 32) - (1 << 30)
            ])
        );
        let Compute::Rescale { rescale, .. } = &step("level").compute else {
            panic!("level is a RESCALE");
        };
        assert!(!rescale.per_channel);
        assert_eq!(rescale.round_below.as_ref().map(|below| below.one), None);
        assert!(matches!(
            rescale.output,
            RescaleOutput::Unsigned {
                zero_point: 128,
                low_bits: 0xFFFF_FFFF,
                most: 255,
            }
        ));
        assert!(matches!(
            unit.params[0].check,
            Some(Check::Each {
                least: -100,
                most: 100,
                least_narrows: true,
                most_narrows: true,
            })
        ));
        assert!(matches!(unit.params[1].check, Some(Check::Table { .. })));
        assert_eq!(unit.bounds.len(), 2);
    }

    /// Each lane spells the function and its outputs in its own language,
    /// and holds a local apart from a name its body calls bare.
    #[test]
    fn each_lane_spells_the_units_names_its_own_way() {
        let (model, _) = mlp();
        let spelled = |language| {
            let names = Names::of(&model, language).expect("every name is apart");
            (names.function, names.outputs, names.fields["cls"].clone())
        };
        assert_eq!(
            spelled(Language::Rust),
            (
                "tensor_graph_mlp".to_string(),
                "TensorGraphMlpOutputs".to_string(),
                "cls".to_string()
            )
        );
        assert_eq!(
            spelled(Language::C11),
            (
                "tensor_graph_mlp".to_string(),
                "tensor_graph_mlp_outputs_t".to_string(),
                "cls".to_string()
            )
        );
        assert_eq!(
            spelled(Language::Go),
            (
                "TensorGraphMlp".to_string(),
                "TensorGraphMlpOutputs".to_string(),
                "Cls".to_string()
            )
        );
        assert_eq!(
            spelled(Language::Swift),
            (
                "tensorGraphMlp".to_string(),
                "Outputs".to_string(),
                "cls".to_string()
            )
        );
        let names = Names::of(&model, Language::C11).expect("every name is apart");
        assert_eq!(names.constants["w1"], "TENSOR_GRAPH_MLP_W1");
        assert_eq!(
            names.bounds["offset"],
            (
                "TENSOR_GRAPH_MLP_SCE_LEAST_OFFSET".to_string(),
                "TENSOR_GRAPH_MLP_SCE_MOST_OFFSET".to_string()
            )
        );
        assert_eq!(local_spelling("range", Language::Python), "range_");
        assert_eq!(
            local_spelling("precondition_", Language::Swift),
            "precondition__"
        );
        assert_eq!(
            local_spelling("precondition", Language::Swift),
            "precondition_"
        );
        assert_eq!(local_spelling("range", Language::Rust), "range");
        // Python's spelling of a local already shifts `len`, so once is enough.
        assert_eq!(local_spelling("len", Language::Python), "len_");
        assert_eq!(local_spelling("len_", Language::Python), "len__");
    }

    /// The function a graph is shares the unit's scope with the names its
    /// body calls bare, so it is refused where it would hide one of them.
    #[test]
    fn a_function_spelled_as_a_name_its_body_calls_is_refused() {
        let (mut model, _) = mlp();
        model.name = "range".to_string();
        let Err(refused) = Names::of(&model, Language::Python) else {
            panic!("Python refuses a function named range");
        };
        assert!(refused.contains("is `range` in Python"), "{refused}");
        assert!(Names::of(&model, Language::Rust).is_ok());
        model.name = "precondition".to_string();
        assert!(Names::of(&model, Language::Swift).is_err());
        assert!(Names::of(&model, Language::Python).is_ok());
    }
}
