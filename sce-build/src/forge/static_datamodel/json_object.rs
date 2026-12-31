// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The judge of a statechart's JSON objects of no schema (docs/adr/0163,
//! "Amendment (2026-12-25)", A1 and A6): how a variable that holds one starts,
//! what an `<assign>` puts into a place of the type, and what carries one out
//! of the machine.
//!
//! A value comes whole from an event, a variable or a restored state, so a
//! variable starts absent, and a place takes one from another place whose value
//! it holds whatever that value is: each of its three bounds is at least the
//! value's. That is proven here, so no store of one can fail, and a place with a
//! smaller bound is refused where it is written, by the types of the two
//! (`expression/type-mismatch`).

use super::{is_null_literal, Carrier, Judge, ScopedNames, WireParam};
use crate::attribute_spelling::AttributeSpelling;
use crate::forge::error::{ExprError, ForgeError, GenerateError, Located};
use crate::forge::expr::Expected;
use crate::forge::expression_site::ExpressionSite;
use crate::forge::types::{InferredType, TypeCtx};
use crate::forge::value_path::{scope_at, variable_place, walk, Place, Step};
use crate::forge::value_type::{fits, json_object_places, JsonObjectType, ValueType, JSON_OBJECT};
use crate::model::{Action, Variable};

impl Judge<'_> {
    /// `var`, a variable of a JSON object of no schema or of an optional one:
    /// `optional<json_object[...]>` with `expr="null"`, as a variable of a
    /// union that may be absent starts. Nothing in a document writes a value of
    /// the type, so a variable that is never absent has no value to start at.
    pub(super) fn json_object_variable(
        &self,
        ctx: &TypeCtx<'_>,
        var: &Variable,
    ) -> Result<(), Located<ForgeError>> {
        let ty = var
            .value_type
            .as_ref()
            .map(|ty| ty.as_attr())
            .unwrap_or_default();
        let optional = var
            .value_type
            .as_ref()
            .is_some_and(|ty| ty.optional_elem().is_some());
        let spelling = var.expr_spelling.as_ref();
        let refused = |rule: &str, at: Option<&AttributeSpelling>| {
            self.rule_at(
                format!(
                    "<data id=\"{}\" sce:type=\"{ty}\" expr=\"{}\">",
                    var.id, var.expr
                ),
                rule,
                at.map(|at| at.row()),
                at.map(|at| at.col()),
                "",
                var.expr.trim(),
            )
        };
        if !optional {
            return Err(refused(
                &format!(
                    "nothing in a document writes a JSON object of no schema, so a variable of \
                     one has no value to start at: declare it optional<{ty}> with expr=\"null\" \
                     ({JSON_OBJECT}, A1)"
                ),
                var.value_type_spelling.as_ref().or(spelling),
            ));
        }
        if !is_null_literal(&var.expr) {
            return Err(refused(
                "an optional JSON object of no schema starts absent, so its expr is `null`: one \
                 is put into it whole where the machine runs",
                spelling.or(var.value_type_spelling.as_ref()),
            ));
        }
        self.expr(
            ctx,
            &var.expr,
            spelling,
            Expected::Slot(super::variable_type(var)),
        )?;
        Ok(())
    }

    /// An `<assign>` to a place of a JSON object of no schema: a variable, or a
    /// field of a record variable. `None` for any other location.
    pub(super) fn json_object_assign(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Option<Result<(), Located<ForgeError>>> {
        let location = action.location.trim();
        let variable = self.scope.variables.iter().find(|v| v.id == location);
        let to = match variable {
            Some(var) => variable_place(var)?,
            None => self.composed_field(ctx, location)?,
        };
        to.ty.json_object()?;
        if is_null_literal(&action.expr) && to.ty.optional_elem().is_some() {
            return Some(Ok(()));
        }
        let (written, spelling) = (action.expr.trim(), action.spellings.get("expr"));
        if let Err(refusal) = self.json_object_into(ctx, &to, &action.expr, spelling) {
            return Some(Err(refusal));
        }
        // A variable takes an element of a list whole and nothing read past
        // one, and a field of a record variable nothing read through an index,
        // as a list is taken whole.
        let refused = match variable {
            Some(_) => self.taken_past_an_element(written),
            None => self.taken_through_an_index(written),
        };
        Some(match refused {
            None => Ok(()),
            Some(why) => Err(self.rule_at(
                format!("<assign location=\"{location}\" expr=\"{written}\">"),
                &why,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                written,
            )),
        })
    }

    /// `written` put into the place `to`, which holds a JSON object of no
    /// schema: the value another place holds, whose type fits `to`'s (A1,
    /// "Assigning"), and nothing else, since no expression makes one.
    pub(super) fn json_object_into(
        &self,
        ctx: &TypeCtx<'_>,
        to: &Place,
        written: &str,
        spelling: Option<&AttributeSpelling>,
    ) -> Result<(), Located<ForgeError>> {
        let ty = self.expr(
            ctx,
            written,
            spelling,
            Expected::Hint(InferredType::Unknown),
        )?;
        let got = match self.whole_place(ctx, written) {
            Some(held) => {
                let base = &self.scope.type_scope;
                let names = ScopedNames {
                    from: scope_at(base, &held.scope),
                    to: scope_at(base, &to.scope),
                };
                if fits(&held.ty, &to.ty, &names).is_ok() {
                    return Ok(());
                }
                held.ty.to_string()
            }
            None => ty.describe(),
        };
        Err(self.json_object_misfit(&to.ty, got, written, spelling))
    }

    /// The refusal of `written`, a value of `got`, where `expected` is.
    fn json_object_misfit(
        &self,
        expected: &ValueType,
        got: String,
        written: &str,
        spelling: Option<&AttributeSpelling>,
    ) -> Located<ForgeError> {
        Located::in_file(
            ExpressionSite::new(written, spelling).place(
                ExprError::TypeMismatch {
                    expected: expected.to_string(),
                    got,
                    observed: Some(written.trim().to_string()),
                }
                .at(None),
            ),
            self.diag_label,
        )
    }

    /// The first JSON object of no schema the value `written` names holds, at
    /// any depth, itself among them; `None` for a value that holds none and for
    /// what names no place.
    fn json_object_held(&self, ctx: &TypeCtx<'_>, written: &str) -> Option<JsonObjectType> {
        let held = self.whole_place(ctx, written)?;
        let scope = scope_at(&self.scope.type_scope, &held.scope)?;
        let first = json_object_places(&held.ty, scope).ok()?.into_iter().next();
        first.map(|place| place.ty)
    }

    /// Refuse a value that crosses out of the machine as text alone, a BasicHTTP
    /// form or the `params` of an `<invoke>` the host runs, where it holds a
    /// JSON object of no schema (A6): a string that holds JSON is no value of
    /// the type, so the wire of one is the object itself.
    pub(super) fn json_object_crosses(
        &self,
        ctx: &TypeCtx<'_>,
        param: &WireParam<'_>,
        element: &str,
        carrier: Carrier,
    ) -> Result<(), Located<ForgeError>> {
        match carrier {
            Carrier::Json => return Ok(()),
            Carrier::Text => {}
        }
        if param.is_static_literal {
            return Ok(());
        }
        let Some(held) = self.json_object_held(ctx, param.written) else {
            return Ok(());
        };
        let at = param.location();
        Err(Located::new(
            GenerateError::unsupported(format!(
                "{} crosses as text alone, and `{}` holds `{held}`, which crosses as the JSON \
                 object it is: a <send> through the SCXML event processor, a <donedata> and a \
                 Mesh request carry one ({JSON_OBJECT}, A6)",
                param.construct(element),
                param.written.trim()
            ))
            .into(),
            self.diag_label,
            at.as_ref().and_then(|at| at.line),
            at.as_ref().and_then(|at| at.col),
        ))
    }

    /// A pair of a `<send>` that gives a field of a JSON object of no schema, or
    /// that carries one, where this document imports the schema of the event:
    /// the value fits the field as it fits a place an `<assign>` writes (A1).
    /// `false` for a pair of neither, and for one of an event no imported
    /// schema declares, which the rule of a value that crosses judges
    /// ([`Judge::wire_param`]).
    pub(super) fn json_object_param(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        param: &WireParam<'_>,
    ) -> Result<bool, Located<ForgeError>> {
        if action.event.is_empty() || param.name.is_empty() || param.written.trim().is_empty() {
            return Ok(false);
        }
        let Some(field) = self
            .lift_schemas
            .iter()
            .find(|(_, schema)| schema.event_name == action.event)
            .and_then(|(alias, _)| {
                let root = Place::of(ValueType::Record {
                    alias: alias.clone(),
                });
                walk(
                    Some(&self.scope.type_scope),
                    &root,
                    &[Step::Field(param.name)],
                )
            })
        else {
            return Ok(false);
        };
        if param.is_static_literal {
            return match field.ty.json_object() {
                Some(_) => Err(self.json_object_misfit(
                    &field.ty,
                    InferredType::Str.describe(),
                    param.written,
                    param.spelling,
                )),
                None => Ok(false),
            };
        }
        let carried = self
            .whole_place(ctx, param.written)
            .is_some_and(|held| held.ty.json_object().is_some());
        if field.ty.json_object().is_none() && !carried {
            return Ok(false);
        }
        self.json_object_into(ctx, &field, param.written, param.spelling)?;
        Ok(true)
    }
}
