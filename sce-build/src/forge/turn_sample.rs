// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a `sce-static` statechart samples when a turn opens (docs/adr/0172): each
//! input its host provides (`<data sce:direction="in">`, D1 and D2) and the
//! instant the turn opened at, `_x.now_ms` (D3).
//!
//! The one reading of a document for both, which the lowering asks where it
//! decides what a machine holds of a turn's sample and whether its target lowers
//! one ([`crate::forge::static_lowering`]), and the compiled class asks where it
//! decides whether a machine is of it ([`crate::effect_plan`]). Each expression
//! of the document is read where the model keeps it, as written: the lowering
//! rewrites what it lowers into other fields and leaves these as they were, so
//! a lowered model answers as the document does.

use crate::forge::error::SourceLocation;
use crate::model::{Action, Datamodel, SCXMLModel, Variable};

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

/// The C type a host answers a ranged input in (docs/adr/0172, D1a and D4), and the
/// declaration of it the machine's header carries before its host's table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C11Ranged {
    /// `<machine>_input_<id>_t`, a struct of the one member `value`.
    pub ty: String,
    /// The type, the bounds as `<MACHINE>_INPUT_<ID>_MIN` and `_MAX`, the checked
    /// constructor `<machine>_input_<id>_from`, which answers false for a number
    /// outside the range, and `<MACHINE>_INPUT_<ID>_OF`, which makes one of a
    /// constant and fails to compile for a constant outside it.
    pub def: String,
}

/// The C spelling of `input`'s range (docs/adr/0172, D1a) for the machine whose
/// symbols begin with `symbol` (its suite prefix and its name): C has no type
/// parameterised by a value, so each ranged input is a type of its own, which the
/// machine's header declares. A bound that is the type's own is no test, so a
/// comparison the compiler would call always true is not written. `None` for an
/// input that declares no range.
pub fn c11_ranged(input: &Variable, symbol: &str) -> Option<C11Ranged> {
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
    Some(C11Ranged { ty, def })
}

/// Whether an expression of `model` reads `_x.now_ms`.
pub fn reads_instant(model: &SCXMLModel) -> bool {
    first_instant_read(model).is_some()
}

/// Where the first expression of `model` that reads `_x.now_ms` stands, in
/// document order of its states, as the element that holds it records its
/// place: `Some(None)` for a read on an element that records none, `None` for a
/// document that reads no instant.
pub fn first_instant_read(model: &SCXMLModel) -> Option<Option<SourceLocation>> {
    let reads = crate::forge::expr::reads_turn_instant;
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
    if let Some(at) = first_in_actions(&model.global_scripts) {
        return Some(at);
    }
    for state in states {
        for transition in &state.transitions {
            if reads(&transition.cond) {
                return Some(transition.source_location.clone());
            }
            if let Some(at) = first_in_actions(&transition.actions) {
                return Some(at);
            }
        }
        let blocks = state
            .on_entry_blocks
            .iter()
            .chain(&state.on_exit_blocks)
            .map(Vec::as_slice)
            .chain([
                state.initial_transition_actions.as_slice(),
                state.initial_history_default_actions.as_slice(),
            ]);
        for block in blocks {
            if let Some(at) = first_in_actions(block) {
                return Some(at);
            }
        }
        for invoke in &state.invokes {
            let base = invoke.base();
            if base
                .params
                .iter()
                .any(|param| reads(&param.expr) || reads(&param.location))
            {
                return Some(base.source_location.clone());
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

/// Where the first action of `actions`, at any depth, that reads `_x.now_ms`
/// stands: in an expression it carries, a `<param>` of it, or the condition of
/// an `<elseif>` it holds.
fn first_in_actions(actions: &[Action]) -> Option<Option<SourceLocation>> {
    let reads = crate::forge::expr::reads_turn_instant;
    let mut found = None;
    for action in actions {
        action.walk(&mut |action: &Action| {
            if found.is_some() {
                return;
            }
            let expressions = [
                action.expr.as_str(),
                action.cond.as_str(),
                action.delayexpr.as_str(),
                action.eventexpr.as_str(),
                action.targetexpr.as_str(),
                action.typeexpr.as_str(),
                action.contentexpr.as_str(),
                action.sendidexpr.as_str(),
                action.array.as_str(),
                action.key.as_str(),
                action.lift_text.as_str(),
            ];
            let read = expressions.into_iter().any(reads)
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
        let input = |written: &str| {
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
        };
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
