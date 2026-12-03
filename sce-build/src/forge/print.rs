// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! `<sce:print>` (docs/adr/0185): what the build reads of a print, said once
//! for the judge that refuses one ([`crate::forge::static_datamodel`]), the
//! lowering that writes it ([`crate::forge::static_lowering`]) and every lane
//! that holds no printer ([`refuse_unserved`]).
//!
//! A print writes the JSON text of a value of the schema `T` its `schema`
//! names, by the one printer over `T`'s JSON binding (D3), into a text place
//! of `N` bytes, its `location`. It is total, and names no refusal, when the
//! longest text of a value of `T`, `J(T)`, is at most `N` and no value of `T`
//! holds a float (D4): nothing it prints can then be refused. Otherwise its
//! `refusal` holds why a value was not printed, `notInLanguage` with the
//! pointer to a float that is not finite or `tooLong` with the bound, and its
//! location is left as it was. The statement raises nothing.

use crate::forge::error::GenerateError;
use crate::forge::standard_host::HostLane;
use crate::forge::value_type::{JsonBinding, JsonBindingError, TypeScope};
use crate::generator::Language;
use crate::host_processor_analyzer::walk_model_actions;
use crate::model::{Action, SCXMLModel};

/// The `action_type` of a `<sce:print>`.
pub const ACTION_TYPE: &str = "sce_print";

/// The lanes whose runtime holds the printer of a type's JSON binding
/// (docs/adr/0185, D8): Rust's, `sce_forge_runtime::grammar::json`. Every
/// other lane, and the Interpreter, refuses a machine that prints by name
/// ([`refuse_unserved`]); a lane joins this list in the change that lands
/// the printer on it.
pub const TEXT_CODEC_LANES: &[HostLane] = &[HostLane::Generated(Language::Rust)];

/// Whether `action` is a `<sce:print>`.
pub fn is_print(action: &Action) -> bool {
    action.action_type == ACTION_TYPE
}

/// How a refusal names the statement: the element and its schema.
pub fn construct(action: &Action) -> String {
    format!("<sce:print schema=\"{}\">", action.print_schema.trim())
}

/// The JSON binding of a value of the schema or union `alias` names
/// (docs/adr/0185, D3): the plan the printer writes it by, `J(T)`, its
/// container depth and its longest pointer to a float. The type is the one a
/// lift of `alias` reads ([`crate::forge::lift::lifted_type`]), so the text
/// a print writes is one the lift of the same schema reads back (D2).
pub fn binding(alias: &str, scope: &TypeScope) -> Result<JsonBinding, JsonBindingError> {
    crate::forge::value_type::json_binding(&crate::forge::lift::lifted_type(alias, scope), scope)
}

/// Whether a print may be refused, and why (docs/adr/0185, D4): the longest
/// text of a value, the bound of the place it is written into, and the
/// longest pointer to a float a value holds. The judge holds a statement's
/// `refusal` to it and the lowering writes the statement's form by it, so
/// the two read one answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Totality {
    /// `J(T)`, in bytes.
    pub longest: u64,
    /// `N`, the bound of the location, in bytes.
    pub bound: u32,
    /// The longest pointer to a float place, `None` where no value holds one.
    pub float: Option<String>,
}

impl Totality {
    /// The totality of a print of a value bound by `binding` into a place of
    /// `bound` bytes.
    pub fn of(binding: &JsonBinding, bound: u32) -> Self {
        Self {
            longest: binding.max_text,
            bound,
            float: binding.float_pointer.clone(),
        }
    }

    /// Whether nothing the print writes can be refused: every text fits the
    /// place, and no value holds a float, which may be no JSON number.
    pub fn is_total(&self) -> bool {
        self.float.is_none() && self.longest <= u64::from(self.bound)
    }

    /// Why, in the words a refusal of the judge says it: the longest text
    /// against the bound, and the float where a value holds one.
    pub fn reason(&self) -> String {
        let mut parts = vec![if self.longest <= u64::from(self.bound) {
            format!(
                "its longest text is {} bytes, within the {} bytes its location holds",
                self.longest, self.bound
            )
        } else {
            format!(
                "its longest text is {} bytes, past the {} bytes its location holds",
                self.longest, self.bound
            )
        }];
        parts.push(match &self.float {
            Some(pointer) => format!(
                "a value of it holds a float at `{pointer}`, which is no JSON number where it is \
                 not finite"
            ),
            None => "no value of it holds a float".to_string(),
        });
        parts.join(", and ")
    }
}

/// Refuse `model` for `lane` when it holds a `<sce:print>` and the lane is not
/// one of [`TEXT_CODEC_LANES`] (docs/adr/0185, D8): the first such statement,
/// in document order, as `codegen/text-codec-not-served`, naming it, the lane
/// and the lanes that serve it. Asked where a machine is written for a lane:
/// for a backend where its artifacts are emitted
/// ([`crate::emit_model_artifacts`]), for the Interpreter where each document
/// of a set is lowered ([`crate::forge::static_js`]).
pub fn refuse_unserved(model: &SCXMLModel, lane: HostLane) -> Result<(), GenerateError> {
    if TEXT_CODEC_LANES.contains(&lane) {
        return Ok(());
    }
    let mut refused: Option<GenerateError> = None;
    walk_model_actions(model, &mut |_state, action| {
        if refused.is_none() && is_print(action) {
            refused = Some(GenerateError::CodegenTextCodecNotServed {
                construct: construct(action),
                lane,
                served_by: TEXT_CODEC_LANES,
                at: action.source_location.clone(),
            });
        }
    });
    refused.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::JsonSite;

    fn binding_of(max_text: u64, float_pointer: Option<&str>) -> JsonBinding {
        JsonBinding {
            root: JsonSite::Number,
            max_text,
            depth: 0,
            float_pointer: float_pointer.map(str::to_string),
        }
    }

    /// Turns red if a print is called total with a text past its place, or
    /// with a float that may be printed as no JSON number (docs/adr/0185, D4).
    #[test]
    fn a_print_is_total_only_within_its_bound_and_with_no_float() {
        assert!(Totality::of(&binding_of(8, None), 8).is_total());
        assert!(!Totality::of(&binding_of(9, None), 8).is_total());
        assert!(!Totality::of(&binding_of(4, Some("/x")), 8).is_total());
        assert!(!Totality::of(&binding_of(4, Some("")), 8).is_total());
    }

    /// Turns red if the judge's words drop the bound or the float's place.
    #[test]
    fn the_reason_names_the_longest_text_the_bound_and_the_float() {
        assert_eq!(
            Totality::of(&binding_of(96, None), 512).reason(),
            "its longest text is 96 bytes, within the 512 bytes its location holds, and no \
             value of it holds a float"
        );
        assert_eq!(
            Totality::of(&binding_of(600, Some("/reading")), 512).reason(),
            "its longest text is 600 bytes, past the 512 bytes its location holds, and a value \
             of it holds a float at `/reading`, which is no JSON number where it is not finite"
        );
    }

    /// Turns red if a lane that holds no printer writes a machine that
    /// prints, or the lane that holds one is refused (docs/adr/0185, D8).
    #[test]
    fn a_print_is_refused_by_name_on_every_lane_but_rust() {
        let mut model = crate::parser::SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                         version="1.0" datamodel="sce-static" initial="s">
                     <datamodel><data id="out" sce:type="string[64]" expr="''"/></datamodel>
                     <state id="s">
                       <onentry><sce:print expr="out" schema="Answer" location="out"/></onentry>
                     </state>
                   </scxml>"#,
                "doc",
            )
            .expect("a print parses under sce-static");
        crate::analyzer::analyze(&mut model, "");
        assert!(refuse_unserved(&model, HostLane::Generated(Language::Rust)).is_ok());
        for lane in Language::ALL
            .iter()
            .copied()
            .filter(|language| *language != Language::Rust)
            .map(HostLane::Generated)
            .chain([HostLane::Interpreter])
        {
            match refuse_unserved(&model, lane) {
                Err(GenerateError::CodegenTextCodecNotServed {
                    construct,
                    lane: refused,
                    served_by,
                    at,
                }) => {
                    assert_eq!(construct, "<sce:print schema=\"Answer\">");
                    assert_eq!(refused, lane);
                    assert_eq!(served_by, TEXT_CODEC_LANES);
                    assert!(at.is_some(), "the refusal is placed on the statement");
                }
                other => panic!("{lane:?} must refuse the print by name, got {other:?}"),
            }
        }
    }
}
