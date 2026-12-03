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

use crate::forge::composed_lowering::RecordEnv;
use crate::forge::error::GenerateError;
use crate::forge::standard_host::HostLane;
use crate::forge::value_type::{
    JsonBinding, JsonBindingError, JsonMember, JsonSite, JsonSlot, TypeScope,
};
use crate::generator::Language;
use crate::host_processor_analyzer::walk_model_actions;
use crate::model::{Action, SCXMLModel};

/// The `action_type` of a `<sce:print>`.
pub const ACTION_TYPE: &str = "sce_print";

/// The lanes whose runtime holds the printer of a type's JSON binding
/// (docs/adr/0185, D8) and the reader of a text by the plan of its grammar
/// (docs/adr/0163, D12): Rust's, `sce_forge_runtime::grammar::json` and
/// `sce_forge_runtime::grammar::text`. Every other lane, and the Interpreter,
/// refuses by name a machine that prints or reads a text by a grammar
/// ([`refuse_unserved`]) and a text codec
/// ([`crate::forge::grammar::refuse_unserved`]); a lane joins this list in the
/// change that lands both on it.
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

/// What the printer is shown of a value of a print (docs/adr/0185, D3): every
/// record, union and enum the plan of its type reaches, each once, by the name
/// the machine holds it by. A target writes one presenter of each, which shows
/// the printer each field by its position in the record's declared order; the
/// plan, not the presenter, decides how a field is written.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Presented {
    /// Each record, by the alias the statechart holds it by.
    pub records: Vec<PresentedRecord>,
    /// Each union, by the name of its document, which the machine names its
    /// type by.
    pub unions: Vec<PresentedUnion>,
    /// Each enum a field holds a value of, by the alias the statechart holds
    /// it by.
    pub enums: std::collections::BTreeSet<String>,
}

/// A record the printer is shown: the statechart's alias of it, and each
/// field the plan writes, by its position in the declared order and its
/// identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentedRecord {
    pub alias: String,
    pub fields: Vec<(usize, String)>,
}

/// A union the printer is shown: the name of its document, and its cases in
/// the order the plan holds them, the declaration order of its tag's enum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentedUnion {
    pub name: String,
    pub cases: Vec<PresentedCase>,
}

/// A case of a union: its variant's declared name, and the statechart's alias
/// of the record it holds, `None` for an empty case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentedCase {
    pub variant: String,
    pub record: Option<String>,
}

/// What the printer is shown of a value whose plan is `root` (docs/adr/0185,
/// D3), its types written in the statechart's scope. A value read whole from the
/// payload of the event a transition takes (`payload`) is shown by the
/// payload's own presenter, so its record is not among the records; what its
/// fields hold is. `Err` names a record or union the machine does not hold.
pub fn presented(
    root: &JsonSite,
    payload: bool,
    records: &dyn RecordEnv,
) -> Result<Presented, String> {
    let mut presented = Presented::default();
    match root {
        JsonSite::Record(record) if payload => {
            let held = records.record(None, &record.alias)?.alias.to_string();
            reach_fields(&record.members, &held, records, &mut presented)?;
        }
        _ => reach(root, None, records, &mut presented)?,
    }
    Ok(presented)
}

/// The fields a record or a case is written with: each member that is a field,
/// by its position and its name, in the order of the positions.
fn fields_of(members: &[JsonMember]) -> Vec<(usize, String)> {
    let mut fields: Vec<(usize, String)> = members
        .iter()
        .filter_map(|member| match &member.slot {
            JsonSlot::Field { position, .. } => Some((*position, member.name.clone())),
            JsonSlot::Tag => None,
        })
        .collect();
    fields.sort();
    fields
}

/// Add to `presented` what a value written at `site`, its types written in the
/// scope `within` names ([`RecordEnv::record`]), reaches at any depth.
fn reach(
    site: &JsonSite,
    within: Option<&str>,
    records: &dyn RecordEnv,
    presented: &mut Presented,
) -> Result<(), String> {
    match site {
        JsonSite::Number
        | JsonSite::Digits
        | JsonSite::Float32
        | JsonSite::Float64
        | JsonSite::Bool
        | JsonSite::Text
        | JsonSite::Bytes
        | JsonSite::Decimal(_) => {}
        JsonSite::Name { alias } => {
            presented.enums.insert(alias.clone());
        }
        JsonSite::Optional(elem) | JsonSite::List { elem, .. } => {
            reach(elem, within, records, presented)?;
        }
        JsonSite::Record(record) => {
            let held = records.record(within, &record.alias)?.alias.to_string();
            if presented.records.iter().any(|r| r.alias == held) {
                return Ok(());
            }
            reach_fields(&record.members, &held, records, presented)?;
            presented.records.push(PresentedRecord {
                alias: held,
                fields: fields_of(&record.members),
            });
        }
        JsonSite::Union(union) => {
            let held = records.union(within, &union.alias)?;
            let (key, name) = (held.key.clone(), held.union.name.clone());
            if presented.unions.iter().any(|u| u.name == name) {
                return Ok(());
            }
            let mut cases = Vec::with_capacity(union.cases.len());
            for case in &union.cases {
                let record = match &case.record {
                    Some(alias) => {
                        let held = records.record(Some(&key), alias)?.alias.to_string();
                        reach_fields(&case.members, &held, records, presented)?;
                        if !presented.records.iter().any(|r| r.alias == held) {
                            presented.records.push(PresentedRecord {
                                alias: held.clone(),
                                fields: fields_of(&case.members),
                            });
                        }
                        Some(held)
                    }
                    None => None,
                };
                cases.push(PresentedCase {
                    variant: case.variant.clone(),
                    record,
                });
            }
            presented.unions.push(PresentedUnion { name, cases });
        }
    }
    Ok(())
}

/// [`reach`] for each field of `members`, the members of a record or a case of
/// the record the statechart holds as `within`.
fn reach_fields(
    members: &[JsonMember],
    within: &str,
    records: &dyn RecordEnv,
    presented: &mut Presented,
) -> Result<(), String> {
    for member in members {
        if let JsonSlot::Field { site, .. } = &member.slot {
            reach(site, Some(within), records, presented)?;
        }
    }
    Ok(())
}

/// Refuse `model` for `lane` when it holds a `<sce:print>` or a
/// `<sce:lift codec>` and the lane is not one of [`TEXT_CODEC_LANES`]
/// (docs/adr/0185, D8; docs/adr/0163, D12): the first such statement, in
/// document order, as `codegen/text-codec-not-served`, naming it, the lane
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
        if refused.is_some() {
            return;
        }
        let named = if is_print(action) {
            Some(construct(action))
        } else if crate::forge::text_lift::is_text_lift(action) {
            Some(crate::forge::text_lift::construct(action))
        } else {
            None
        };
        if let Some(named) = named {
            refused = Some(GenerateError::CodegenTextCodecNotServed {
                construct: named,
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
    /// prints, or the lane that holds one is refused (docs/adr/0185, D8). The
    /// machine is the committed fixture the scenarios replay: a print names a
    /// schema the document imports, which a parse of text with no place on
    /// disk reads none of.
    #[test]
    fn a_print_is_refused_by_name_on_every_lane_but_rust() {
        let statechart = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/static_datamodel/static_print.scxml");
        let mut model = crate::parser::SCXMLParser::new()
            .parse_file(statechart.to_str().expect("a UTF-8 path"))
            .unwrap_or_else(|e| panic!("the print fixture parses: {e:?}"));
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
                    assert_eq!(construct, "<sce:print schema=\"Order\">");
                    assert_eq!(refused, lane);
                    assert_eq!(served_by, TEXT_CODEC_LANES);
                    assert!(at.is_some(), "the refusal is placed on the statement");
                }
                other => panic!("{lane:?} must refuse the print by name, got {other:?}"),
            }
        }
    }

    /// Turns red if a lane whose runtime holds no reader of a text by a plan
    /// writes a machine that lifts a text by a codec's grammar, or the lane
    /// that holds one is refused (docs/adr/0163, D12). The machine is the
    /// committed fixture the scenario replays: its codec is a document beside
    /// it, which a parse of text with no place on disk reads none of.
    #[test]
    fn a_lift_by_a_codec_is_refused_by_name_on_every_lane_but_rust() {
        let statechart = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/static_datamodel/static_lift_version.scxml");
        let mut model = crate::parser::SCXMLParser::new()
            .parse_file(statechart.to_str().expect("a UTF-8 path"))
            .unwrap_or_else(|e| panic!("the lift fixture parses: {e:?}"));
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
                    assert_eq!(construct, "<sce:lift codec=\"VersionText\">");
                    assert_eq!(refused, lane);
                    assert_eq!(served_by, TEXT_CODEC_LANES);
                    assert!(at.is_some(), "the refusal is placed on the statement");
                }
                other => panic!("{lane:?} must refuse the lift by name, got {other:?}"),
            }
        }
    }
}
