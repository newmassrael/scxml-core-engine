// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a `sce-static` statechart samples when a turn opens (docs/adr/0172): each
//! input its host provides (`<data sce:direction="in">`, D1 and D2) and the
//! instant the turn opened at, `_x.now_ms` (D3). And the position its session has
//! taken in, `_x.position` (docs/adr/0116, "Amendment of 2026-12-25", item 9),
//! which moves between turns alone, so a turn reads one value of it as well.
//!
//! The one reading of a document for each, which the lowering asks where it
//! decides what a machine holds of a turn's sample and whether its target lowers
//! one ([`crate::forge::static_lowering`]), and the compiled class asks where it
//! decides whether a machine is of it ([`crate::effect_plan`]). Each expression
//! of the document is read where the model keeps it, as written: the lowering
//! rewrites what it lowers into other fields and leaves these as they were, so
//! a lowered model answers as the document does.

use crate::forge::error::SourceLocation;
use crate::model::{Action, Datamodel, Invoke, MeshRpcTarget, SCXMLModel, Variable};

/// Whether `model` samples anything when a turn opens: it is a `sce-static`
/// statechart that declares an input or reads `_x.now_ms`.
pub fn samples(model: &SCXMLModel) -> bool {
    model.datamodel == Datamodel::SceStatic
        && (inputs(model).next().is_some() || reads_instant(model))
}

/// Each input `model` declares, in declaration order.
pub fn inputs(model: &SCXMLModel) -> impl Iterator<Item = &Variable> {
    model.variables.iter().filter(|v| v.is_input())
}

/// The Rust type a host answers `input` in where it declares a range
/// (docs/adr/0172, D1a and D4): the runtime's ranged integer of its width, with
/// the range as the type's parameters, so a value outside it cannot be handed
/// over. `None` for an input that declares no range, answered in the type it
/// is held in.
pub fn rust_ranged_type(input: &Variable) -> Option<String> {
    use crate::forge::model::SceType;
    let range = input.input_range?;
    let width = match input.value_type.as_ref()?.scalar()? {
        SceType::Uint8 => "RangedU8",
        SceType::Uint16 => "RangedU16",
        SceType::Uint32 => "RangedU32",
        SceType::Uint64 => "RangedU64",
        SceType::Int8 => "RangedI8",
        SceType::Int16 => "RangedI16",
        SceType::Int32 => "RangedI32",
        SceType::Int64 => "RangedI64",
        _ => return None,
    };
    Some(format!(
        "::sce_rust_runtime::{width}<{}, {}>",
        range.min, range.max
    ))
}

/// The least and the most value of the fixed-width integer `ty`; `None` for any
/// other type, whose input declares no range (docs/adr/0172, D1a).
fn integer_bounds(ty: &crate::forge::model::SceType) -> Option<(i128, i128, u32, bool)> {
    use crate::forge::model::SceType;
    let (bits, signed) = match ty {
        SceType::Uint8 => (8, false),
        SceType::Uint16 => (16, false),
        SceType::Uint32 => (32, false),
        SceType::Uint64 => (64, false),
        SceType::Int8 => (8, true),
        SceType::Int16 => (16, true),
        SceType::Int32 => (32, true),
        SceType::Int64 => (64, true),
        _ => return None,
    };
    let (min, max) = if signed {
        (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
    } else {
        (0, (1i128 << bits) - 1)
    };
    Some((min, max, bits, signed))
}

/// `value`, a bound of an input of the integer type `bits` wide and `signed` or not,
/// as C and C++ spell a constant of that type: through the `<stdint.h>` macro of
/// its width, the least value of a signed type as the expression it has to be, since
/// no literal of the type spells it.
fn c_family_bound(value: i128, bits: u32, signed: bool) -> String {
    match (signed, value) {
        (false, _) => format!("UINT{bits}_C({value})"),
        (true, v) if v >= 0 => format!("INT{bits}_C({v})"),
        (true, v) if v == -(1i128 << (bits - 1)) => {
            format!("(-INT{bits}_C({}) - 1)", -(v + 1))
        }
        (true, v) => format!("(-INT{bits}_C({}))", -v),
    }
}

/// The C++ type a host answers `input` in where it declares a range (docs/adr/0172,
/// D1a and D4): the Forge runtime's ranged integer (`sce/forge/ranged.h`) of the
/// type it is held in, with the range as its parameters, whose only constructors are
/// a checked one and one for a constant that fails to compile outside the range.
/// `None` for an input that declares no range, answered in the type it is held in.
pub fn cpp_ranged_type(input: &Variable) -> Option<String> {
    let range = input.input_range?;
    let held = input.value_type.as_ref()?.scalar()?;
    let (_, _, bits, signed) = integer_bounds(held)?;
    Some(format!(
        "::SCE::Forge::Ranged<{}, {}, {}>",
        crate::forge::generator::cpp_type(held),
        c_family_bound(range.min, bits, signed),
        c_family_bound(range.max, bits, signed)
    ))
}

/// The type of its own a host answers a ranged input in (docs/adr/0172, D1a and D4),
/// on a lane with no type parameterised by a value (C11, Go, Python, Kotlin, Swift),
/// and the declaration of it the machine's source carries before its host's interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangedInputType {
    /// The type's name: C11's `<machine>_input_<id>_t`, a struct of the one member
    /// `value` ([`c11_ranged`]); Go's, Python's, Kotlin's and Swift's
    /// `<Machine>Input<Id>` ([`go_ranged`], [`python_ranged`], [`kotlin_ranged`],
    /// [`swift_ranged`]).
    pub ty: String,
    /// The type, its bounds and its checked constructor, which answers no value for a
    /// number outside the range: C11's `<MACHINE>_INPUT_<ID>_MIN` and `_MAX`, its
    /// `<machine>_input_<id>_from`, which answers false, and its
    /// `<MACHINE>_INPUT_<ID>_OF`, which makes one of a constant and fails to compile
    /// for a constant outside it; Go's `New<Machine>Input<Id>`, which answers false;
    /// Python's class, whose constructor raises `ValueError`; Kotlin's `MIN`, `MAX`
    /// and `of`, which answers null; Swift's `range` and `init?(_:)`, which answers nil.
    pub def: String,
}

/// The C spelling of `input`'s range (docs/adr/0172, D1a) for the machine whose
/// symbols begin with `symbol` (its suite prefix and its name): C has no type
/// parameterised by a value, so each ranged input is a type of its own, which the
/// machine's header declares. A bound that is the type's own is no test, so a
/// comparison the compiler would call always true is not written. `None` for an
/// input that declares no range.
pub fn c11_ranged(input: &Variable, symbol: &str) -> Option<RangedInputType> {
    let range = input.input_range?;
    let held = input.value_type.as_ref()?.scalar()?;
    let (type_min, type_max, bits, signed) = integer_bounds(held)?;
    let base = crate::forge::generator::c_type(held);
    let id = crate::filters::to_snake_case(input.id.clone());
    let stem = format!("{symbol}_input_{id}");
    let ty = format!("{stem}_t");
    let upper = stem.to_ascii_uppercase();
    let (min, max) = (
        c_family_bound(range.min, bits, signed),
        c_family_bound(range.max, bits, signed),
    );
    let tests = |value: &str| {
        let mut tests = Vec::new();
        if range.min > type_min {
            tests.push(format!("({value}) >= {upper}_MIN"));
        }
        if range.max < type_max {
            tests.push(format!("({value}) <= {upper}_MAX"));
        }
        tests
    };
    let held_in = tests("value");
    let check = if held_in.is_empty() {
        String::new()
    } else {
        format!(
            "    if (!({})) {{\n        return false;\n    }}\n",
            held_in.join(" && ")
        )
    };
    let literal = tests("LITERAL");
    let literal = if literal.is_empty() {
        "1".to_string()
    } else {
        literal.join(" && ")
    };
    let def = format!(
        "/* docs/adr/0172, D1a: the input `{input_id}` as its host hands it, a {base} within\n   \
         [{min}, {max}]. Made by `{stem}_from`, which answers false for a number outside\n   \
         the range, or by `{upper}_OF` for a constant, which fails to compile outside it;\n   \
         `value` is the number the machine reads. */\n\
         #define {upper}_MIN {min}\n\
         #define {upper}_MAX {max}\n\
         typedef struct {stem} {{\n    {base} value;\n}} {ty};\n\
         static inline bool {stem}_from({base} value, {ty} *out) {{\n\
         {check}    out->value = value;\n    return true;\n}}\n\
         #define {upper}_OF(LITERAL) \\\n    \
         (({ty}){{.value = ((void)sizeof(char[({literal}) ? 1 : -1]), (LITERAL))}})\n",
        input_id = input.id,
    );
    Some(RangedInputType { ty, def })
}

/// The name of the type of its own a Go, Python, Kotlin or Swift host answers the
/// ranged input `input` of the machine `machine` in: `<Machine>Input<Id>`, the
/// machine's name beside every other type of the machine's, since a Go package or a
/// Swift module holds the types of every machine in it.
fn own_ranged_type_name(input: &Variable, machine: &str) -> String {
    format!(
        "{machine}Input{}",
        crate::filters::to_pascal_case(input.id.clone())
    )
}

/// The Go spelling of `input`'s range (docs/adr/0172, D1a) for the machine
/// `machine`: the Go forge runtime's `ranged.Of` over a zero-size type of the
/// input's own whose two methods answer the range's ends, named for the input, and
/// the checked constructor `New<Machine>Input<Id>`, which answers false for a
/// number outside the range. Go evaluates no constant through a type parameter, so
/// the range is a type and not two parameters of one. `None` for an input that
/// declares no range.
pub fn go_ranged(input: &Variable, machine: &str) -> Option<RangedInputType> {
    let range = input.input_range?;
    let held = input.value_type.as_ref()?.scalar()?;
    // A range is declared of a fixed-width integer alone.
    integer_bounds(held)?;
    let base = crate::forge::generator::go_type(held);
    let ty = own_ranged_type_name(input, machine);
    let def = format!(
        "// {ty} is the input `{input_id}` as its host hands it, a {base} within\n\
         // [{min}, {max}] (docs/adr/0172, D1a): made by New{ty}, which answers false\n\
         // for a number outside the range, so what the machine reads with Get is a\n\
         // number of it.\n\
         type {ty} = ranged.Of[{base}, {ty}Range]\n\
         \n\
         // {ty}Range is the range of the input `{input_id}`.\n\
         type {ty}Range struct{{}}\n\
         \n\
         // Least is the least number of the range.\n\
         func ({ty}Range) Least() {base} {{ return {min} }}\n\
         \n\
         // Most is the most number of the range.\n\
         func ({ty}Range) Most() {base} {{ return {max} }}\n\
         \n\
         // New{ty} returns value as the input `{input_id}`, or false where it lies\n\
         // outside the range.\n\
         func New{ty}(value {base}) ({ty}, bool) {{\n\
         \treturn ranged.New[{base}, {ty}Range](value)\n\
         }}\n",
        input_id = input.id,
        min = range.min,
        max = range.max,
    );
    Some(RangedInputType { ty, def })
}

/// `value`, a bound of an input of the integer type `held`, as Kotlin spells a
/// constant of that type: the type's own least or most value by its name, since the
/// least of a signed type has no literal; an unsigned number with `u`, which takes
/// the width of the constant it is; a `Long` with `L`; any other as its digits,
/// which take the width of the constant they are.
fn kotlin_bound(value: i128, held: &crate::forge::model::SceType) -> Option<String> {
    use crate::forge::model::SceType;
    let (type_min, type_max, _, signed) = integer_bounds(held)?;
    let name = crate::forge::generator::kotlin_type(held);
    Some(if value == type_min {
        format!("{name}.MIN_VALUE")
    } else if value == type_max {
        format!("{name}.MAX_VALUE")
    } else if !signed {
        format!("{value}u")
    } else if matches!(held, SceType::Int64) {
        format!("{value}L")
    } else {
        value.to_string()
    })
}

/// The Kotlin spelling of `input`'s range (docs/adr/0172, D1a) for the machine
/// `machine`: Kotlin has no type parameterised by a value, so each ranged input is a
/// value class of its own over the number, whose constructor is private and whose
/// companion's `of` answers null for a number outside the range. A bound that is the
/// type's own is no test, as C11's is not. `None` for an input that declares no range.
pub fn kotlin_ranged(input: &Variable, machine: &str) -> Option<RangedInputType> {
    let range = input.input_range?;
    let held = input.value_type.as_ref()?.scalar()?;
    let (type_min, type_max, _, _) = integer_bounds(held)?;
    let base = crate::forge::generator::kotlin_type(held);
    let ty = own_ranged_type_name(input, machine);
    let (min, max) = (
        kotlin_bound(range.min, held)?,
        kotlin_bound(range.max, held)?,
    );
    let mut tests = Vec::new();
    if range.min > type_min {
        tests.push("value >= MIN");
    }
    if range.max < type_max {
        tests.push("value <= MAX");
    }
    let made = if tests.is_empty() {
        format!("{ty}(value)")
    } else {
        format!("if ({}) {ty}(value) else null", tests.join(" && "))
    };
    let def = format!(
        "/**\n \
         * docs/adr/0172, D1a: the input `{input_id}` as its host hands it, a `{base}` from\n \
         * [MIN] to [MAX]. Made by [of], which answers null for a number outside the range;\n \
         * [value] is the number the machine reads.\n \
         */\n\
         @kotlin.jvm.JvmInline\n\
         value class {ty} private constructor(val value: {base}) {{\n    \
         companion object {{\n        \
         /** The least number the input takes. */\n        \
         const val MIN: {base} = {min}\n\n        \
         /** The most number the input takes. */\n        \
         const val MAX: {base} = {max}\n\n        \
         /** [value] as the input, or null for a number outside [MIN] to [MAX]. */\n        \
         fun of(value: {base}): {ty}? = {made}\n    \
         }}\n\
         }}\n",
        input_id = input.id,
    );
    Some(RangedInputType { ty, def })
}

/// The Python spelling of `input`'s range (docs/adr/0172, D1a) for the machine
/// `machine`: a class of the input's own over the Python forge runtime's `Ranged`,
/// an `int` whose constructor raises `ValueError` for a number outside the range
/// the class names. `None` for an input that declares no range.
pub fn python_ranged(input: &Variable, machine: &str) -> Option<RangedInputType> {
    let range = input.input_range?;
    let held = input.value_type.as_ref()?.scalar()?;
    // A range is declared of a fixed-width integer alone.
    integer_bounds(held)?;
    let ty = own_ranged_type_name(input, machine);
    let def = format!(
        "class {ty}(sce_ranged.Ranged):\n    \
         \"\"\"The input `{input_id}` as its host hands it, an int within [{min}, {max}]\n    \
         (docs/adr/0172, D1a): made only within the range, so a number outside it\n    \
         raises ValueError where it is made, and `new` answers None for one.\"\"\"\n\
         \n    \
         LEAST = {min}\n    \
         MOST = {max}\n",
        input_id = input.id,
        min = range.min,
        max = range.max,
    );
    Some(RangedInputType { ty, def })
}

/// `value`, a bound of an input of the integer type `held`, as Swift spells a
/// constant of that type: the type's own least or most value by its name, any other
/// as its digits, which take the width of the range they bound, a negative one in
/// parentheses, since `...-1` would be read as an operator `...-`.
fn swift_bound(value: i128, held: &crate::forge::model::SceType) -> Option<String> {
    let (type_min, type_max, _, _) = integer_bounds(held)?;
    let name = crate::forge::generator::swift_type(held);
    Some(if value == type_min {
        format!("{name}.min")
    } else if value == type_max {
        format!("{name}.max")
    } else if value < 0 {
        format!("({value})")
    } else {
        value.to_string()
    })
}

/// The Swift spelling of `input`'s range (docs/adr/0172, D1a) for the machine
/// `machine`: Swift has no type parameterised by a value, so each ranged input is a
/// struct of its own over the number, made only by its failable initializer, which
/// answers nil for a number outside the range. `None` for an input that declares no
/// range.
pub fn swift_ranged(input: &Variable, machine: &str) -> Option<RangedInputType> {
    let range = input.input_range?;
    let held = input.value_type.as_ref()?.scalar()?;
    let base = crate::forge::generator::swift_type(held);
    let ty = own_ranged_type_name(input, machine);
    let (min, max) = (swift_bound(range.min, held)?, swift_bound(range.max, held)?);
    let def = format!(
        "/// docs/adr/0172, D1a: the input `{input_id}` as its host hands it, a `{base}` within\n\
         /// `range`. Made by `init?(_:)`, which answers nil for a number outside the range;\n\
         /// `value` is the number the machine reads.\n\
         public struct {ty}: Hashable, Sendable {{\n    \
         /// The numbers the input takes.\n    \
         public static let range: ClosedRange<{base}> = {min}...{max}\n\n    \
         /// The number the machine reads.\n    \
         public let value: {base}\n\n    \
         /// `value` as the input, or nil for a number outside `range`.\n    \
         public init?(_ value: {base}) {{\n        \
         guard Self.range.contains(value) else {{\n            \
         return nil\n        \
         }}\n        \
         self.value = value\n    \
         }}\n\
         }}\n",
        input_id = input.id,
    );
    Some(RangedInputType { ty, def })
}

/// Whether an expression of `model` reads `_x.now_ms`.
pub fn reads_instant(model: &SCXMLModel) -> bool {
    first_read(model, crate::forge::expr::TURN_INSTANT).is_some()
}

/// Where the first expression of the `sce-static` statechart `model` that reads
/// `_x.position` stands, as [`first_read`] answers it; `None` for a document of
/// another data model, whose `_x` holds no such variable.
pub fn position_read(model: &SCXMLModel) -> Option<Option<SourceLocation>> {
    (model.datamodel == Datamodel::SceStatic)
        .then(|| first_read(model, crate::forge::expr::SESSION_POSITION))
        .flatten()
}

/// Whether `model`, or a child it can start locally, at any depth, reads
/// `_x.position` ([`position_read`]).
pub fn position_read_in_tree(model: &SCXMLModel) -> bool {
    position_read(model).is_some() || child_reading_position(model).is_some()
}

/// A child a machine starts locally that reads `_x.position`, or starts one
/// that does: its name, and where the `<invoke>` that starts it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildReadingPosition {
    /// The child's name, a candidate's file stem for a hybrid `<invoke>`.
    pub child: String,
    /// Where the `<invoke>` stands, `None` for one that records no place.
    pub at: Option<SourceLocation>,
}

/// The first child `model` can start locally (`<invoke type="scxml">`, a
/// candidate of a hybrid one among them), in document order of its states,
/// that reads `_x.position` at any depth, as the parse recorded it of each
/// child document it read.
pub fn child_reading_position(model: &SCXMLModel) -> Option<ChildReadingPosition> {
    let mut states: Vec<_> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    states
        .into_iter()
        .flat_map(|state| &state.invokes)
        .find_map(|invoke| {
            let (common, candidates) = match invoke {
                Invoke::Scxml(info) => (&info.common, None),
                Invoke::Hybrid(info) => (&info.common, Some(&info.candidates)),
                Invoke::MeshRpc(_) | Invoke::Unsupported(_) => return None,
            };
            let child = if common.child_reads_position {
                common.child_name.clone()
            } else {
                candidates?
                    .iter()
                    .find(|candidate| candidate.child_reads_position)?
                    .stem
                    .clone()
            };
            Some(ChildReadingPosition {
                child,
                at: common.base.source_location.clone(),
            })
        })
}

/// Where the first expression of `model` that reads `path`, a variable the
/// platform holds under `_x`, stands, in document order of its states, as the
/// element that holds it records its place: `Some(None)` for a read on an
/// element that records none, `None` for a document that reads it nowhere.
fn first_read(model: &SCXMLModel, path: &str) -> Option<Option<SourceLocation>> {
    let reads = |written: &str| crate::forge::expr::reads_platform_variable(written, path);
    let blocks = model.content_blocks();
    let mut states: Vec<_> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    for var in model
        .variables
        .iter()
        .chain(states.iter().flat_map(|state| state.datamodel.iter()))
    {
        if reads(&var.expr) || var.record_fields.iter().any(|field| reads(&field.expr)) {
            return Some(var.source_location.clone());
        }
    }
    if let Some(at) = first_in_actions(&model.global_scripts, path) {
        return Some(at);
    }
    for state in states {
        for transition in &state.transitions {
            if reads(&transition.cond) {
                return Some(transition.source_location.clone());
            }
            if let Some(at) = first_in_actions(&transition.actions, path) {
                return Some(at);
            }
        }
        // The state's eventless content, a `<history>`'s default transition at
        // the history's parent.
        for block in blocks
            .iter()
            .filter(|block| block.state == state.id && block.site.is_eventless())
        {
            if let Some(at) = first_in_actions(block.actions(), path) {
                return Some(at);
            }
        }
        for invoke in &state.invokes {
            let base = invoke.base();
            if invoke_expressions(invoke).into_iter().any(reads)
                || base
                    .params
                    .iter()
                    .any(|param| reads(&param.expr) || reads(&param.location))
            {
                return Some(base.source_location.clone());
            }
            if let Some(at) = first_in_actions(finalize_actions(invoke), path) {
                return Some(at);
            }
        }
        if let Some(done) = &state.donedata {
            for param in &done.params {
                let read = [param.expr.as_deref(), param.location.as_deref()]
                    .into_iter()
                    .flatten()
                    .any(reads);
                if read {
                    return Some(param.source_location.clone());
                }
            }
            if let crate::model::DoneDataContent::Expression(expr) = &done.content {
                if reads(expr) {
                    return Some(done.content_location.clone());
                }
            }
        }
    }
    None
}

/// The expressions `invoke` carries beside its `<param>`s: the source it
/// computes and the content it hands.
fn invoke_expressions(invoke: &Invoke) -> Vec<&str> {
    match invoke {
        Invoke::Scxml(_) => Vec::new(),
        Invoke::Hybrid(info) => vec![info.srcexpr.as_str(), info.contentexpr.as_str()],
        Invoke::MeshRpc(info) => match &info.target {
            MeshRpcTarget::SrcExpr { srcexpr } => vec![srcexpr.as_str()],
            MeshRpcTarget::Src { .. } => Vec::new(),
        },
        Invoke::Unsupported(info) => vec![info.srcexpr.as_str(), info.contentexpr.as_str()],
    }
}

/// The actions of `invoke`'s `<finalize>`, empty for one that has none.
fn finalize_actions(invoke: &Invoke) -> &[Action] {
    match invoke {
        Invoke::Scxml(info) => &info.finalize_actions,
        Invoke::Hybrid(info) => &info.finalize_actions,
        Invoke::MeshRpc(_) | Invoke::Unsupported(_) => &[],
    }
}

/// Where the first action of `actions`, at any depth, that reads `path`
/// stands: in an expression it carries, the index of a place it writes, a
/// `<param>` or an `<sce:set>` of it, or the condition of an `<elseif>` it
/// holds.
fn first_in_actions(actions: &[Action], path: &str) -> Option<Option<SourceLocation>> {
    let reads = |written: &str| crate::forge::expr::reads_platform_variable(written, path);
    let mut found = None;
    for action in actions {
        action.walk(&mut |action: &Action| {
            if found.is_some() {
                return;
            }
            let expressions = [
                action.expr.as_str(),
                action.location.as_str(),
                action.cond.as_str(),
                action.delayexpr.as_str(),
                action.eventexpr.as_str(),
                action.targetexpr.as_str(),
                action.typeexpr.as_str(),
                action.contentexpr.as_str(),
                action.sendidexpr.as_str(),
                action.answers.as_str(),
                action.observed_origin.as_str(),
                action.observed_version.as_str(),
                action.array.as_str(),
                action.key.as_str(),
                action.limit.as_str(),
                action.lift_text.as_str(),
            ];
            let read = expressions.into_iter().any(reads)
                || action.render_sets.iter().any(|set| reads(&set.expr))
                || action
                    .graph_statement
                    .as_ref()
                    .is_some_and(|statement| reads(&statement.roots))
                || action
                    .params
                    .iter()
                    .any(|param| reads(&param.expr) || reads(&param.location))
                || action
                    .nested_blocks()
                    .iter()
                    .filter_map(|block| block.cond)
                    .any(reads);
            if read {
                found = Some(action.source_location.clone());
            }
        });
        if found.is_some() {
            return found;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(body: &str) -> SCXMLModel {
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                     version="1.0" datamodel="sce-static" initial="a">
                 <datamodel>
                   <data id="heard_ms" sce:type="uint64" sce:direction="in"/>
                   <data id="t" sce:type="uint64" expr="0"/>
                 </datamodel>
                 <state id="a">{body}</state>
                 <state id="heard"><transition event="seen" cond="heard_ms &gt; 0" target="a"/></state>
               </scxml>"#
        );
        crate::parser::SCXMLParser::new()
            .parse_string(&text, "t")
            .expect("the document parses")
    }

    /// A document whose one input, `lease_ms`, is declared with `written`.
    fn lease_input(written: &str) -> SCXMLModel {
        crate::parser::SCXMLParser::new()
            .parse_string(
                &format!(
                    r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                             version="1.0" datamodel="sce-static" initial="a">
                         <datamodel><data id="lease_ms" {written} sce:direction="in"/></datamodel>
                         <state id="a"><transition event="go" cond="lease_ms &gt; 0"/></state>
                       </scxml>"#
                ),
                "t",
            )
            .expect("the document parses")
    }

    /// A read of the instant is found wherever an expression stands: a guard, a
    /// statement, a `delayexpr`, an `<elseif>`, a `<param>`.
    #[test]
    fn a_read_of_the_instant_is_found_wherever_it_stands() {
        for body in [
            r#"<transition event="go" cond="_x.now_ms &gt; 0"/>"#,
            r#"<onentry><assign location="t" expr="_x.now_ms"/></onentry>"#,
            r#"<onentry><send event="go" delayexpr="(_x.now_ms + heard_ms) + 'ms'"/></onentry>"#,
            r#"<onentry><if cond="t === 0"><log expr="1"/><elseif cond="_x.now_ms === t"/><log expr="2"/></if></onentry>"#,
            r##"<onentry><send event="go" target="#_internal"><param name="at" expr="_x.now_ms"/></send></onentry>"##,
        ] {
            let model = parse(body);
            assert!(reads_instant(&model), "{body}");
            assert!(samples(&model), "{body}");
        }
    }

    /// And in each other expression a statement or an `<invoke>` carries: the
    /// index of a place a statement writes, the limit of an `<sce:append>`, an
    /// `<sce:set>` of an `<sce:render>`, the roots of a statement over a graph,
    /// the source and the content an `<invoke>` computes, and what its
    /// `<finalize>` runs. Red if one of them is left out, whose machine would
    /// read an instant it does not hold.
    #[test]
    fn a_read_of_the_instant_is_found_in_every_expression_carried() {
        let read = || crate::forge::expr::TURN_INSTANT.to_string();
        let assign = Action {
            expr: read(),
            ..Action::default()
        };
        for action in [
            assign.clone(),
            Action {
                location: format!("ns[{}]", read()),
                ..Action::default()
            },
            Action {
                limit: read(),
                ..Action::default()
            },
            Action {
                render_sets: vec![crate::model::RenderSet {
                    name: "at".to_string(),
                    expr: read(),
                    expr_spelling: None,
                }],
                ..Action::default()
            },
            Action {
                graph_statement: Some(crate::model::GraphStatement {
                    roots: read(),
                    ..Default::default()
                }),
                ..Action::default()
            },
        ] {
            assert!(
                first_in_actions(&[action], crate::forge::expr::TURN_INSTANT).is_some(),
                "a statement's expression is read"
            );
        }
        for invoke in [
            Invoke::Unsupported(crate::model::UnsupportedInvokeInfo {
                srcexpr: read(),
                ..Default::default()
            }),
            Invoke::Unsupported(crate::model::UnsupportedInvokeInfo {
                contentexpr: read(),
                ..Default::default()
            }),
            Invoke::MeshRpc(crate::model::MeshRpcInvokeInfo {
                target: MeshRpcTarget::SrcExpr { srcexpr: read() },
                ..Default::default()
            }),
            Invoke::Hybrid(crate::model::HybridInvokeInfo {
                srcexpr: read(),
                ..Default::default()
            }),
            Invoke::Scxml(crate::model::ScxmlInvokeInfo {
                finalize_actions: vec![assign],
                ..Default::default()
            }),
        ] {
            let mut model = parse(r#"<transition event="go" cond="t &gt; 0"/>"#);
            assert!(!reads_instant(&model));
            model
                .states
                .get_mut("a")
                .expect("the state")
                .invokes
                .push(invoke);
            assert!(reads_instant(&model), "an invocation's expression is read");
        }
    }

    /// docs/adr/0172, D1a: an input that declares a range is answered in the
    /// ranged integer of its width, an open end at its type's own; one that
    /// declares none is answered in the type it is held in.
    #[test]
    fn a_ranged_input_is_answered_in_the_ranged_integer_of_its_width() {
        let answered = |written: &str| {
            let model = crate::parser::SCXMLParser::new()
                .parse_string(
                    &format!(
                        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                                 version="1.0" datamodel="sce-static" initial="a">
                             <datamodel><data id="x" {written} sce:direction="in"/></datamodel>
                             <state id="a"><transition event="go" cond="x &gt; 0"/></state>
                           </scxml>"#
                    ),
                    "t",
                )
                .expect("the document parses");
            let input = inputs(&model).next().expect("the input");
            rust_ranged_type(input)
        };
        assert_eq!(
            answered(r#"sce:type="uint64" sce:range-min="1" sce:range-max="9223372036854775807""#)
                .as_deref(),
            Some("::sce_rust_runtime::RangedU64<1, 9223372036854775807>")
        );
        assert_eq!(
            answered(r#"sce:type="int32" sce:range-min="-5""#).as_deref(),
            Some("::sce_rust_runtime::RangedI32<-5, 2147483647>")
        );
        assert_eq!(
            answered(r#"sce:type="uint8" sce:range-max="9""#).as_deref(),
            Some("::sce_rust_runtime::RangedU8<0, 9>")
        );
        assert_eq!(answered(r#"sce:type="uint64""#), None);
    }

    /// docs/adr/0172, D1a: C++ answers a ranged input in the Forge runtime's ranged
    /// integer and C in a type of its own per input, each bound spelled as a constant
    /// of the input's width; a bound that is the type's own is no test of C's, and an
    /// input that declares no range is answered in its own type on both.
    #[test]
    fn a_ranged_input_is_answered_in_c_and_cpp_by_its_range() {
        let input = lease_input;
        let model = input(r#"sce:type="uint64" sce:range-min="1000" sce:range-max="3600000""#);
        let lease = inputs(&model).next().expect("the input");
        assert_eq!(
            cpp_ranged_type(lease).as_deref(),
            Some("::SCE::Forge::Ranged<uint64_t, UINT64_C(1000), UINT64_C(3600000)>")
        );
        let c = c11_ranged(lease, "lease").expect("a ranged input");
        assert_eq!(c.ty, "lease_input_lease_ms_t");
        for held in [
            "#define LEASE_INPUT_LEASE_MS_MIN UINT64_C(1000)",
            "#define LEASE_INPUT_LEASE_MS_MAX UINT64_C(3600000)",
            "typedef struct lease_input_lease_ms {\n    uint64_t value;\n} lease_input_lease_ms_t;",
            "static inline bool lease_input_lease_ms_from(uint64_t value, lease_input_lease_ms_t *out) {",
            "if (!((value) >= LEASE_INPUT_LEASE_MS_MIN && (value) <= LEASE_INPUT_LEASE_MS_MAX)) {",
            "#define LEASE_INPUT_LEASE_MS_OF(LITERAL) \\\n",
            "char[((LITERAL) >= LEASE_INPUT_LEASE_MS_MIN && (LITERAL) <= LEASE_INPUT_LEASE_MS_MAX) ? 1 : -1]",
        ] {
            assert!(c.def.contains(held), "no `{held}` in:\n{}", c.def);
        }

        // An unsigned input whose least value is its type's tests only its most.
        let model = input(r#"sce:type="uint8" sce:range-max="9""#);
        let c = c11_ranged(inputs(&model).next().expect("the input"), "m").expect("ranged");
        assert!(
            c.def.contains("if (!((value) <= M_INPUT_LEASE_MS_MAX)) {")
                && !c.def.contains("(value) >= M_INPUT_LEASE_MS_MIN"),
            "{}",
            c.def
        );
        // The least value of a signed type is spelled as the expression it has to be.
        let model = input(r#"sce:type="int64" sce:range-max="-1""#);
        let signed = inputs(&model).next().expect("the input");
        assert_eq!(
            cpp_ranged_type(signed).as_deref(),
            Some(
                "::SCE::Forge::Ranged<int64_t, (-INT64_C(9223372036854775807) - 1), (-INT64_C(1))>"
            )
        );

        let model = input(r#"sce:type="uint64""#);
        let plain = inputs(&model).next().expect("the input");
        assert_eq!(cpp_ranged_type(plain), None);
        assert_eq!(c11_ranged(plain, "m"), None);
    }

    /// docs/adr/0172, D1a: Go and Python answer a ranged input in a type of its own,
    /// named for the machine and the input, whose ends are the range's, an open end at
    /// its type's own; an input that declares no range is answered in its own type.
    #[test]
    fn a_ranged_input_is_answered_in_go_and_python_by_a_type_of_its_own() {
        let model =
            lease_input(r#"sce:type="uint64" sce:range-min="1000" sce:range-max="3600000""#);
        let lease = inputs(&model).next().expect("the input");
        let go = go_ranged(lease, "StaticLease").expect("a ranged input");
        assert_eq!(go.ty, "StaticLeaseInputLeaseMs");
        for held in [
            "type StaticLeaseInputLeaseMs = ranged.Of[uint64, StaticLeaseInputLeaseMsRange]\n",
            "type StaticLeaseInputLeaseMsRange struct{}\n",
            "func (StaticLeaseInputLeaseMsRange) Least() uint64 { return 1000 }\n",
            "func (StaticLeaseInputLeaseMsRange) Most() uint64 { return 3600000 }\n",
            "func NewStaticLeaseInputLeaseMs(value uint64) (StaticLeaseInputLeaseMs, bool) {\n\
             \treturn ranged.New[uint64, StaticLeaseInputLeaseMsRange](value)\n}\n",
        ] {
            assert!(go.def.contains(held), "no `{held}` in:\n{}", go.def);
        }
        let python = python_ranged(lease, "StaticLease").expect("a ranged input");
        assert_eq!(python.ty, "StaticLeaseInputLeaseMs");
        assert!(
            python
                .def
                .starts_with("class StaticLeaseInputLeaseMs(sce_ranged.Ranged):\n    \"\"\"")
                && python
                    .def
                    .ends_with("\n\n    LEAST = 1000\n    MOST = 3600000\n"),
            "{}",
            python.def
        );

        // A signed range keeps its negative end, and its open end is the type's own.
        let model = lease_input(r#"sce:type="int8" sce:range-min="-5""#);
        let signed = inputs(&model).next().expect("the input");
        let go = go_ranged(signed, "M").expect("a ranged input");
        assert!(
            go.def
                .contains("func (MInputLeaseMsRange) Least() int8 { return -5 }")
                && go
                    .def
                    .contains("func (MInputLeaseMsRange) Most() int8 { return 127 }"),
            "{}",
            go.def
        );
        let python = python_ranged(signed, "M").expect("a ranged input");
        assert!(
            python.def.ends_with("LEAST = -5\n    MOST = 127\n"),
            "{}",
            python.def
        );

        let model = lease_input(r#"sce:type="uint64""#);
        let plain = inputs(&model).next().expect("the input");
        assert_eq!(go_ranged(plain, "M"), None);
        assert_eq!(python_ranged(plain, "M"), None);
    }

    /// docs/adr/0172, D1a: Kotlin and Swift answer a ranged input in a type of their
    /// own per input, named for the machine and the input, made only by a checked
    /// constructor; each bound is a constant of the input's width, the type's own least
    /// or most value by its name, and a bound that is the type's own is no test of
    /// Kotlin's. An input that declares no range has no type of its own.
    #[test]
    fn a_ranged_input_is_answered_in_kotlin_and_swift_by_a_type_of_its_own() {
        let input = lease_input;
        let model = input(r#"sce:type="uint64" sce:range-min="1000" sce:range-max="3600000""#);
        let lease = inputs(&model).next().expect("the input");
        let kotlin = kotlin_ranged(lease, "StaticLease").expect("a ranged input");
        assert_eq!(kotlin.ty, "StaticLeaseInputLeaseMs");
        for held in [
            "@kotlin.jvm.JvmInline\nvalue class StaticLeaseInputLeaseMs private constructor(val value: ULong) {",
            "        const val MIN: ULong = 1000u\n",
            "        const val MAX: ULong = 3600000u\n",
            "        fun of(value: ULong): StaticLeaseInputLeaseMs? = if (value >= MIN && value <= MAX) StaticLeaseInputLeaseMs(value) else null\n",
        ] {
            assert!(kotlin.def.contains(held), "no `{held}` in:\n{}", kotlin.def);
        }
        let swift = swift_ranged(lease, "StaticLease").expect("a ranged input");
        assert_eq!(swift.ty, "StaticLeaseInputLeaseMs");
        for held in [
            "public struct StaticLeaseInputLeaseMs: Hashable, Sendable {",
            "    public static let range: ClosedRange<UInt64> = 1000...3600000\n",
            "    public let value: UInt64\n",
            "    public init?(_ value: UInt64) {\n        guard Self.range.contains(value) else {\n            return nil\n        }\n        self.value = value\n    }\n",
        ] {
            assert!(swift.def.contains(held), "no `{held}` in:\n{}", swift.def);
        }

        // An unsigned input whose least value is its type's tests only its most, and
        // names its least by the type's own.
        let model = input(r#"sce:type="uint8" sce:range-max="9""#);
        let small = inputs(&model).next().expect("the input");
        let kotlin = kotlin_ranged(small, "M").expect("ranged");
        assert!(
            kotlin
                .def
                .contains("const val MIN: UByte = UByte.MIN_VALUE\n")
                && kotlin.def.contains("const val MAX: UByte = 9u\n")
                && kotlin
                    .def
                    .contains("= if (value <= MAX) MInputLeaseMs(value) else null\n"),
            "{}",
            kotlin.def
        );
        let swift = swift_ranged(small, "M").expect("ranged");
        assert!(
            swift.def.contains("ClosedRange<UInt8> = UInt8.min...9\n"),
            "{}",
            swift.def
        );
        // The least value of a signed type has no literal, and a 64-bit one is a `Long`.
        let model = input(r#"sce:type="int64" sce:range-max="-1""#);
        let signed = inputs(&model).next().expect("the input");
        let kotlin = kotlin_ranged(signed, "M").expect("ranged");
        assert!(
            kotlin
                .def
                .contains("const val MIN: Long = Long.MIN_VALUE\n")
                && kotlin.def.contains("const val MAX: Long = -1L\n")
                && kotlin
                    .def
                    .contains("= if (value <= MAX) MInputLeaseMs(value) else null\n"),
            "{}",
            kotlin.def
        );
        let swift = swift_ranged(signed, "M").expect("ranged");
        assert!(
            swift
                .def
                .contains("ClosedRange<Int64> = Int64.min...(-1)\n"),
            "{}",
            swift.def
        );

        let model = input(r#"sce:type="uint64""#);
        let plain = inputs(&model).next().expect("the input");
        assert_eq!(kotlin_ranged(plain, "M"), None);
        assert_eq!(swift_ranged(plain, "M"), None);
    }

    /// docs/adr/0116, "Amendment of 2026-12-25", item 9: the first read of the
    /// position is found where it stands, on the element that holds it, and is no
    /// read of the turn's sample; a document of another data model reads none.
    /// Red if the walk is asked for another path, or answers a later read.
    #[test]
    fn the_first_read_of_the_position_is_found_where_it_stands() {
        let model = parse(
            "\n<transition event=\"go\" cond=\"_x.position &gt; t\">\n\
             <assign location=\"t\" expr=\"_x.position\"/>\n</transition>\n",
        );
        let at = position_read(&model)
            .expect("the guard reads it")
            .expect("a transition records its place");
        let guard = model.states["a"].transitions[0].source_location.clone();
        assert_eq!(Some(at), guard);
        assert!(!reads_instant(&model));
        assert!(position_read_in_tree(&model));

        let assigned = parse(
            r#"<transition event="go"><assign location="t" expr="_x.position + 1"/></transition>"#,
        );
        assert_eq!(
            position_read(&assigned),
            Some(
                assigned.states["a"].transitions[0].actions[0]
                    .source_location
                    .clone()
            )
        );

        assert_eq!(
            position_read(&parse(
                r#"<transition event="go" cond="_x.now_ms &gt; t"/>"#
            )),
            None
        );
        let mut scripted = model;
        scripted.datamodel = Datamodel::EcmaScript;
        assert_eq!(position_read(&scripted), None);
    }

    /// docs/adr/0116, "Amendment of 2026-12-25", item 10: a child that reads the
    /// position, as the parse recorded it on its `<invoke>` or on a candidate of a
    /// hybrid one, is found and named. Red if either record is not asked, or the
    /// wrong candidate is named.
    #[test]
    fn a_child_that_reads_the_position_is_named() {
        use crate::model::{
            HybridInvokeInfo, InvokeCandidate, InvokeSessionCommon, ScxmlInvokeInfo,
        };
        let starting = |invoke: Invoke| {
            let mut model = parse("");
            model
                .states
                .get_mut("a")
                .expect("the state a")
                .invokes
                .push(invoke);
            model
        };
        let named = |model: &SCXMLModel| child_reading_position(model).map(|read| read.child);
        let kid = |reads: bool| {
            starting(Invoke::Scxml(ScxmlInvokeInfo {
                common: InvokeSessionCommon {
                    child_name: "kid".to_string(),
                    child_reads_position: reads,
                    ..Default::default()
                },
                ..Default::default()
            }))
        };
        assert_eq!(named(&kid(true)).as_deref(), Some("kid"));
        assert!(position_read_in_tree(&kid(true)));
        assert_eq!(named(&kid(false)), None);
        assert!(!position_read_in_tree(&kid(false)));
        let hybrid = starting(Invoke::Hybrid(HybridInvokeInfo {
            candidates: [("first", false), ("second", true)]
                .into_iter()
                .map(|(stem, reads)| InvokeCandidate {
                    stem: stem.to_string(),
                    child_reads_position: reads,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }));
        assert_eq!(named(&hybrid).as_deref(), Some("second"));
    }

    /// A document that reads no instant reads none, and samples only for its
    /// inputs; a name that only resembles the instant is no read of it.
    #[test]
    fn a_document_that_reads_no_instant_samples_only_its_inputs() {
        let model = parse(r#"<transition event="go" cond="t &gt; heard_ms"/>"#);
        assert!(!reads_instant(&model));
        assert!(samples(&model), "the input is sampled");
        assert_eq!(
            inputs(&model).map(|v| v.id.as_str()).collect::<Vec<_>>(),
            ["heard_ms"]
        );
    }
}
