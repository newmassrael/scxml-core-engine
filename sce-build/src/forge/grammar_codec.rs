// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A text codec printed for the lanes that serve it (docs/adr/0163, D6): the
//! plan [`crate::forge::grammar::plan`] folds from its grammar, printed as the
//! `'static` tables of the runtime's `sce_forge_runtime::grammar::text::Plan`,
//! which one walker reads for every codec. No code is printed per rule. Beside
//! the plan the unit prints the one binder of the codec's type, which writes
//! each site of the plan where its steps lead, and `read`, the entry point a
//! host and a statechart's `<sce:lift codec>` alike read a text by, in a
//! workspace its caller holds (docs/adr/0208).

use crate::forge::composed_lowering::rust_case_ident;
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::import_context::{import_type_scope, ImportContext};
use crate::forge::lang_ctx::LangCtx;

use crate::forge::grammar::{PathStep, PlanNode, PlanPoint, SiteAction, TextPlan, END};
use crate::forge::local_spelling::event_schema_field_ident;
use crate::forge::model::{CodecModel, GrammarTokenValue, SceType};
use crate::forge::schema_unit_type::{
    holds_storage, rust_enum_type, rust_payload_path, rust_scope_type, rust_storage_arguments,
    rust_union_path,
};
use crate::forge::value_type::{ScopedCase, ScopedUnion, TypeScope, ValueType};
use crate::language::Language;

/// The forge runtime's reader of a text by a plan, whose `Bind` the binder a
/// unit prints implements.
const RUST_TEXT: &str = "::sce_forge_runtime::grammar::text";

/// The Rust unit of the text codec `m`: the scanner of each point of its plan,
/// the plan's nodes, `PLAN`, the plan a read walks, and the binder of its type
/// with the entry point `read` over both (docs/adr/0208). A grammar that fails
/// a check of docs/adr/0163, D2 or D3 is refused by the check's own code before
/// anything is printed, and a type no binder holds a value of by name.
pub fn render_rust(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
    options: &crate::compile_options::ForgeCompileOptions,
) -> Result<String, ForgeError> {
    let scope = import_type_scope(imports);
    let plan = crate::forge::grammar::plan(m, &scope)?;
    let refused = |why: String| -> ForgeError {
        GenerateError::unsupported_at(
            format!("the text codec '{}' has no Rust binder: {why}", m.name),
            m.source_location.clone(),
        )
        .into()
    };
    let root = m
        .grammar
        .as_ref()
        .map(|grammar| &grammar.sce_type)
        .ok_or_else(|| refused("it holds no grammar".to_string()))?;
    let binder = RustBinder {
        scope: &scope,
        options,
    };
    let arms = binder.arms(&plan, root).map_err(refused)?;
    let generic = holds_storage(root, &scope);
    let l = LangCtx::new(Language::Rust, imports);
    let mut ctx = l.base_context(&m.name);
    ctx.insert("codec_name".into(), m.name.clone().into());
    // docs/adr/0137, amendment of 2026-12-13: a text its document states is
    // exchanged per link is read by a function out of line and cold.
    ctx.insert("frame_read_cold".into(), m.frequency.is_per_link().into());
    ctx.insert("state_type".into(), plan.state_type().into());
    ctx.insert(
        "unicode_version".into(),
        sce_rust_regexp::UNICODE_VERSION.into(),
    );
    ctx.insert("points".into(), points(&plan).into());
    ctx.insert("nodes".into(), nodes(&plan).into());
    ctx.insert("root".into(), plan.root.into());
    ctx.insert("depth".into(), plan.depth.into());
    ctx.insert("tabulated_states".into(), plan.tabulated_states.into());
    ctx.insert("tabulated".into(), plan.tabulated.into());
    ctx.insert(
        "value_type".into(),
        rust_scope_type(root, &scope, options)
            .map_err(refused)?
            .into(),
    );
    ctx.insert("generic".into(), generic.into());
    ctx.insert("storage".into(), rust_storage_arguments(generic).into());
    ctx.insert(
        "blank".into(),
        binder.blank(root, &scope).map_err(refused)?.into(),
    );
    ctx.insert("token_arms".into(), arms.tokens.into());
    ctx.insert("begin_arms".into(), arms.begins.into());
    l.render(env, "codec_grammar", ctx)
}

/// Where an arm of a binder stands as it walks a site's steps: the value read
/// itself, through the binder's reference (`self.0`); a local a step bound a
/// mutable reference to; or a place spelled as a path from either.
enum Place {
    Root,
    Bound(String),
    Path(String),
}

impl Place {
    /// The place, as a field or a method of it is reached, through any
    /// reference.
    fn reached(&self) -> String {
        match self {
            Self::Root => "self.0".to_string(),
            Self::Bound(spelled) | Self::Path(spelled) => spelled.clone(),
        }
    }

    /// A mutable reference to the place.
    fn borrowed(&self) -> String {
        match self {
            Self::Root => "&mut *self.0".to_string(),
            Self::Bound(local) => local.clone(),
            Self::Path(path) => format!("&mut {path}"),
        }
    }

    /// The place, as an assignment writes it.
    fn written(&self) -> String {
        match self {
            Self::Root => "*self.0".to_string(),
            Self::Bound(local) => format!("*{local}"),
            Self::Path(path) => path.clone(),
        }
    }
}

/// The arms of a binder: one per site of its plan, each the steps to its place
/// and what is written there, under the method of the runtime's `Bind` that
/// answers the site.
#[derive(Debug, Default)]
struct Arms {
    /// The sites a token's lexeme is converted at (`Bind::token`).
    tokens: String,
    /// The sites a value is begun at (`Bind::begin`).
    begins: String,
}

/// The Rust binder of a text codec's type (docs/adr/0163, D6; docs/adr/0208):
/// each value it writes spelled in the types the units of the codec's imports
/// declare, named through their documents' modules, so a site at any depth
/// writes into the value the unit's `read` returns.
struct RustBinder<'s> {
    /// The codec's own scope, which its type's aliases are read in.
    scope: &'s TypeScope,
    options: &'s crate::compile_options::ForgeCompileOptions,
}

impl<'s> RustBinder<'s> {
    /// The arm of each site of `plan`, its place typed by walking `root`, the
    /// codec's type, from the codec's scope. `Err` names a step the type does
    /// not have or a write the place does not take, which the checks of the
    /// grammar against its type (docs/adr/0163, D3) rule out.
    fn arms(&self, plan: &TextPlan, root: &ValueType) -> Result<Arms, String> {
        let mut arms = Arms::default();
        for (index, site) in plan.sites.iter().enumerate() {
            let mut arm = String::new();
            let mut place = Place::Root;
            let mut ty = root.clone();
            let mut scope: &'s TypeScope = self.scope;
            for (depth, step) in site.path.iter().enumerate() {
                let local = format!("sce_p{depth}");
                let (next, next_scope, next_place) = match (step, &ty) {
                    (PathStep::Field(field), ValueType::Record { alias }) => {
                        let record = scope.records.get(alias).ok_or_else(|| {
                            format!("`record:{alias}` names no record the codec imports")
                        })?;
                        let (_, declared) = record
                            .fields
                            .iter()
                            .find(|(id, _)| id == field)
                            .ok_or_else(|| {
                                format!("`record:{alias}` declares no field `{field}`")
                            })?;
                        (
                            declared.clone(),
                            &record.scope,
                            Place::Path(format!(
                                "{}.{}",
                                place.reached(),
                                event_schema_field_ident(field, Language::Rust)
                            )),
                        )
                    }
                    (PathStep::Present, ValueType::Optional { elem }) => {
                        arm.push_str(&format!(
                            "let {local} = match {} {{ Some(v) => v, None => {RUST_TEXT}::disagrees() }}; ",
                            place.borrowed()
                        ));
                        (elem.as_ref().clone(), scope, Place::Bound(local))
                    }
                    (PathStep::Last, ValueType::List { elem, .. }) => {
                        arm.push_str(&format!(
                            "let {local} = match {}.as_mut_slice().last_mut() {{ Some(v) => v, \
                             None => {RUST_TEXT}::disagrees() }}; ",
                            place.reached()
                        ));
                        (elem.as_ref().clone(), scope, Place::Bound(local))
                    }
                    (PathStep::Case(variant), ValueType::Union { alias }) => {
                        let union = self.union(scope, alias)?;
                        let record = union
                            .cases
                            .iter()
                            .find(|case| &case.variant.name == variant)
                            .and_then(|case| case.record.clone())
                            .ok_or_else(|| {
                                format!(
                                    "`union:{alias}` has no case `{variant}` that holds a record"
                                )
                            })?;
                        let case = format!(
                            "{}::{}",
                            rust_union_path(union, self.options),
                            rust_case_ident(variant)
                        );
                        // A union of one case is matched by a pattern that
                        // cannot fail, which leaves no arm unreachable.
                        if union.cases.len() == 1 {
                            arm.push_str(&format!("let {case}({local}) = {}; ", place.borrowed()));
                        } else {
                            arm.push_str(&format!(
                                "let {local} = match {} {{ {case}(v) => v, _ => {RUST_TEXT}::disagrees() }}; ",
                                place.borrowed()
                            ));
                        }
                        (
                            ValueType::Record { alias: record },
                            &union.scope,
                            Place::Bound(local),
                        )
                    }
                    (step, ty) => {
                        return Err(format!(
                            "the step {step:?} has no place in a value of `{ty}`"
                        ))
                    }
                };
                ty = next;
                scope = next_scope;
                place = next_place;
            }
            let (written, begun) = match &site.action {
                SiteAction::Token { value, lower, .. } => {
                    let read = match (value, &ty) {
                        (
                            GrammarTokenValue::Text,
                            ValueType::Text { .. } | ValueType::Regexp { .. },
                        ) => {
                            format!("{RUST_TEXT}::text(lexeme, {lower})?")
                        }
                        (GrammarTokenValue::Decimal, ValueType::Scalar(_)) => {
                            format!("{RUST_TEXT}::decimal(lexeme)?")
                        }
                        (GrammarTokenValue::Hex, ValueType::Scalar(_)) => {
                            format!("{RUST_TEXT}::hex(lexeme)?")
                        }
                        (value, ty) => {
                            return Err(format!(
                                "a token of the value {value:?} binds no place of `{ty}`"
                            ))
                        }
                    };
                    (format!("{} = {read};", place.written()), false)
                }
                SiteAction::Present => {
                    let ValueType::Optional { elem } = &ty else {
                        return Err(format!("a value of `{ty}` is never made present"));
                    };
                    (
                        format!("{} = Some({});", place.written(), self.blank(elem, scope)?),
                        true,
                    )
                }
                SiteAction::Push => {
                    let ValueType::List { elem, .. } = &ty else {
                        return Err(format!("a value of `{ty}` takes no element"));
                    };
                    (
                        format!(
                            "if {}.push({}).is_err() {{ {RUST_TEXT}::disagrees() }}",
                            place.reached(),
                            self.blank(elem, scope)?
                        ),
                        true,
                    )
                }
                SiteAction::Case(variant) => {
                    let ValueType::Union { alias } = &ty else {
                        return Err(format!("a value of `{ty}` holds no case `{variant}`"));
                    };
                    let union = self.union(scope, alias)?;
                    let case = union
                        .cases
                        .iter()
                        .find(|case| &case.variant.name == variant)
                        .ok_or_else(|| format!("`union:{alias}` has no case `{variant}`"))?;
                    (
                        format!("{} = {};", place.written(), self.case_value(union, case)?),
                        true,
                    )
                }
                SiteAction::Variant(variant) => {
                    let ValueType::Scalar(SceType::Enum(reference)) = &ty else {
                        return Err(format!("a value of `{ty}` is no variant `{variant}`"));
                    };
                    let declared = scope.enums.get(&reference.alias).ok_or_else(|| {
                        format!("`enum:{}` names no enum the codec imports", reference.alias)
                    })?;
                    if !declared.variants.iter().any(|v| &v.name == variant) {
                        return Err(format!(
                            "`enum:{}` declares no variant `{variant}`",
                            reference.alias
                        ));
                    }
                    (
                        format!(
                            "{} = {};",
                            place.written(),
                            crate::forge::enum_naming::variant_ref(
                                Language::Rust,
                                &rust_enum_type(declared, self.options),
                                &declared.name,
                                variant
                            )
                        ),
                        true,
                    )
                }
            };
            let line = format!("            {index} => {{ {arm}{written} }}\n");
            if begun {
                arms.begins.push_str(&line);
            } else {
                arms.tokens.push_str(&line);
            }
        }
        Ok(arms)
    }

    /// The union `alias` names in `scope`.
    fn union(&self, scope: &'s TypeScope, alias: &str) -> Result<&'s ScopedUnion, String> {
        scope
            .unions
            .get(alias)
            .ok_or_else(|| format!("`union:{alias}` names no union the codec imports"))
    }

    /// The value of `union` in its case `case`, the case's record blank.
    fn case_value(&self, union: &ScopedUnion, case: &ScopedCase) -> Result<String, String> {
        let ident = format!(
            "{}::{}",
            rust_union_path(union, self.options),
            rust_case_ident(&case.variant.name)
        );
        Ok(match &case.record {
            Some(record) => format!(
                "{ident}({})",
                self.blank(
                    &ValueType::Record {
                        alias: record.clone()
                    },
                    &union.scope
                )?
            ),
            None => ident,
        })
    }

    /// The value of `ty`, its aliases read in `scope`, that a read starts from
    /// and a begun place is written as (docs/adr/0163, D6): a number and a
    /// decimal zero, `false`, the first variant of an enum, the empty text,
    /// byte string and list, an absent optional, a record of such values, and
    /// a union in its first case. A text the grammar reads writes every place
    /// of the value the grammar names, and the value is returned only where
    /// the read succeeds, so none of these is ever read as a value of a text.
    /// Every type a unit holds has one, those no grammar binds among them: the
    /// first case of a union may be one no rule reads, whose record holds any
    /// type. `Err` names a type the scope does not resolve, or one no unit
    /// holds.
    fn blank(&self, ty: &ValueType, scope: &TypeScope) -> Result<String, String> {
        Ok(match ty {
            ValueType::Scalar(SceType::Enum(reference)) => {
                let declared = scope.enums.get(&reference.alias).ok_or_else(|| {
                    format!("`enum:{}` names no enum the codec imports", reference.alias)
                })?;
                let first = declared
                    .variants
                    .first()
                    .ok_or_else(|| format!("`enum:{}` declares no variant", reference.alias))?;
                crate::forge::enum_naming::variant_ref(
                    Language::Rust,
                    &rust_enum_type(declared, self.options),
                    &declared.name,
                    &first.name,
                )
            }
            ValueType::Scalar(SceType::Bool) => "false".to_string(),
            ValueType::Scalar(SceType::Float32 | SceType::Float64) => "0.0".to_string(),
            ValueType::Scalar(
                SceType::Uint8
                | SceType::Uint16
                | SceType::Uint32
                | SceType::Uint64
                | SceType::Int8
                | SceType::Int16
                | SceType::Int32
                | SceType::Int64,
            ) => "0".to_string(),
            // A text or a byte string that states no bound, which no grammar
            // binds: the empty value of whichever type the unit spells it in.
            ValueType::Scalar(SceType::String | SceType::Bytes) => {
                "::core::default::Default::default()".to_string()
            }
            ValueType::Decimal(decimal) => format!(
                "<{}>::ZERO",
                crate::forge::composed_lowering::rust_decimal_type(*decimal)
            ),
            ValueType::Text { .. } | ValueType::Regexp { .. } => {
                "::sce_forge_runtime::portable::SceString::new()".to_string()
            }
            ValueType::Bytes { .. } => "::sce_forge_runtime::portable::SceBytes::new()".to_string(),
            ValueType::Optional { .. } => "None".to_string(),
            ValueType::List { .. } => {
                "::sce_forge_runtime::portable::BoundedList::new()".to_string()
            }
            ValueType::Record { alias } => {
                let record = scope
                    .records
                    .get(alias)
                    .ok_or_else(|| format!("`record:{alias}` names no record the codec imports"))?;
                let fields = record
                    .fields
                    .iter()
                    .map(|(id, field)| -> Result<String, String> {
                        Ok(format!(
                            "{}: {}",
                            event_schema_field_ident(id, Language::Rust),
                            self.blank(field, &record.scope)?
                        ))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                format!(
                    "{} {{ {} }}",
                    rust_payload_path(record, self.options),
                    fields.join(", ")
                )
            }
            ValueType::Union { alias } => {
                let union = scope
                    .unions
                    .get(alias)
                    .ok_or_else(|| format!("`union:{alias}` names no union the codec imports"))?;
                let first = union
                    .cases
                    .first()
                    .ok_or_else(|| format!("`union:{alias}` declares no case"))?;
                self.case_value(union, first)?
            }
            other => {
                return Err(format!(
                    "a value of `{other}` is held by no binder of a text codec"
                ))
            }
        })
    }
}

/// A terminal as the template prints it: its number, or `END` for the end of
/// the text, which the runtime names by that constant.
fn terminal(terminal: u32) -> String {
    if terminal == END {
        "END".to_string()
    } else {
        terminal.to_string()
    }
}

/// Terminals, as the elements of an array.
fn terminals(list: &[u32]) -> String {
    list.iter()
        .map(|t| terminal(*t))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `values` written one after another, as the elements of an array.
fn listed<T: std::fmt::Display>(values: impl Iterator<Item = T>) -> String {
    values
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Each point of `plan`, as the template prints it: its scanner's parts, the
/// terminal each of its states reads, where its Reps's table is kept and
/// whether the text may end there.
fn points(plan: &TextPlan) -> Vec<serde_json::Value> {
    plan.points
        .iter()
        .enumerate()
        .map(|(index, point)| point_context(index, point))
        .collect()
}

fn point_context(index: usize, point: &PlanPoint) -> serde_json::Value {
    let table = point.table.as_ref().map(|printed| {
        serde_json::json!({
            "classes": listed(printed.classes().iter()),
            "next": listed(printed.transitions().iter()),
            "next_len": printed.transitions().len(),
            "accepting": listed(printed.accepting().iter()),
            "states": printed.accepting().len(),
            "start": printed.start(),
            "dead": match printed.dead() {
                Some(dead) => format!("Some({dead})"),
                None => "None".to_string(),
            },
        })
    });
    let tabulation = point.tabulation.map(|(states_before, before)| {
        serde_json::json!({ "states_before": states_before, "index": before })
    });
    serde_json::json!({
        "index": index,
        "table": table,
        "ends": terminals(&point.ends),
        "ends_len": point.ends.len(),
        "tabulation": tabulation,
        "end": point.end,
    })
}

/// Each node of `plan`, as the template prints it: its kind and the numbers it
/// holds, a list of terminals as the elements of an array.
fn nodes(plan: &TextPlan) -> Vec<serde_json::Value> {
    plan.nodes
        .iter()
        .map(|node| match node {
            PlanNode::Seq(parts) => serde_json::json!({
                "kind": "seq",
                "parts": listed(parts.iter()),
            }),
            PlanNode::Literal { point, terminal: t } => serde_json::json!({
                "kind": "literal",
                "point": point,
                "terminal": terminal(*t),
            }),
            PlanNode::Token {
                point,
                terminal: t,
                site,
            } => serde_json::json!({
                "kind": "token",
                "point": point,
                "terminal": terminal(*t),
                "site": site,
            }),
            PlanNode::Field { member, body } => serde_json::json!({
                "kind": "field",
                "member": member,
                "body": body,
            }),
            PlanNode::Optional {
                point,
                starts,
                site,
                body,
            } => serde_json::json!({
                "kind": "optional",
                "point": point,
                "starts": terminals(starts),
                "site": site,
                "body": body,
            }),
            PlanNode::List(list) => serde_json::json!({
                "kind": "list",
                "first": list.first,
                "next": list.next,
                "starts": terminals(&list.starts),
                "prefix": list.prefix.map(terminal),
                "separator": list.separator.map(terminal),
                "site": list.site,
                "body": list.body,
                "min": list.min,
                "max": list.max,
            }),
            PlanNode::Choice {
                point,
                alternatives,
            } => serde_json::json!({
                "kind": "choice",
                "point": point,
                "alternatives": alternatives
                    .iter()
                    .map(|alternative| serde_json::json!({
                        "starts": terminals(&alternative.starts),
                        "site": alternative.site,
                        "body": alternative.body,
                    }))
                    .collect::<Vec<_>>(),
            }),
            PlanNode::End { point } => serde_json::json!({
                "kind": "end",
                "point": point,
            }),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::DecimalType;

    /// docs/adr/0208: a read starts from a value of the codec's type, so every
    /// type a unit holds has one, a type no grammar binds among them, which a
    /// union's first case may hold where no rule reads that case. Turns red if
    /// a number, a decimal, a text or a byte string with no bound, or an
    /// optional value loses its blank value or is spelled as another.
    #[test]
    fn a_blank_value_is_spelled_for_a_type_no_grammar_binds() {
        let scope = TypeScope::default();
        let options = crate::compile_options::ForgeCompileOptions::default();
        let binder = RustBinder {
            scope: &scope,
            options: &options,
        };
        let decimal = DecimalType::new(5, 2).expect("decimal(5, 2) is a type");
        let empty = "::core::default::Default::default()";
        for (ty, blank) in [
            (ValueType::Scalar(SceType::Uint64), "0"),
            (ValueType::Scalar(SceType::Int8), "0"),
            (ValueType::Scalar(SceType::Bool), "false"),
            (ValueType::Scalar(SceType::Float64), "0.0"),
            (ValueType::Scalar(SceType::String), empty),
            (ValueType::Scalar(SceType::Bytes), empty),
            (
                ValueType::Decimal(decimal),
                "<::sce_forge_runtime::portable::decimal::Decimal32<5, 2>>::ZERO",
            ),
            (
                ValueType::Optional {
                    elem: Box::new(ValueType::Scalar(SceType::Uint8)),
                },
                "None",
            ),
        ] {
            assert_eq!(binder.blank(&ty, &scope), Ok(blank.to_string()), "{ty}");
        }
    }

    /// A record or a union the codec's scope does not resolve has no blank
    /// value, and the refusal names it: the unit is refused by name before a
    /// binder that names a type no import declares is printed. Turns red if a
    /// blank value is spelled for an alias the scope does not hold.
    #[test]
    fn a_type_the_scope_does_not_resolve_has_no_blank_value() {
        let scope = TypeScope::default();
        let options = crate::compile_options::ForgeCompileOptions::default();
        let binder = RustBinder {
            scope: &scope,
            options: &options,
        };
        for (ty, named) in [
            (
                ValueType::Record {
                    alias: "Missing".to_string(),
                },
                "`record:Missing` names no record the codec imports",
            ),
            (
                ValueType::Union {
                    alias: "Missing".to_string(),
                },
                "`union:Missing` names no union the codec imports",
            ),
        ] {
            assert_eq!(binder.blank(&ty, &scope), Err(named.to_string()), "{ty}");
        }
    }
}
