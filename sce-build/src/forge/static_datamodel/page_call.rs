// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The judge of a page a statechart reads of a view it holds (docs/adr/0194,
//! D6): `<assign location="page" expr="events.page(…, after, limit)"/>`.
//!
//! The call is judged where it stands whole ([`Judge::page_assign`]), its
//! arguments each as a value assigned to a variable of its parameter's type is,
//! and every other read of a view an expression makes is refused where the
//! expression is ([`Judge::view_misread`]).

use std::ops::Range;

use super::{is_null_literal, Judge};
use crate::attribute_spelling::AttributeSpelling;
use crate::forge::error::{ExprError, ForgeError, Located, ValidationError};
use crate::forge::expr::{Expected, Refusal};
use crate::forge::expression_site::ExpressionSite;
use crate::forge::model::{AlgorithmValueType, SceType};
use crate::forge::types::{InferredType, OptionalElem, TypeCtx};
use crate::forge::value_path::Place;
use crate::forge::value_type::ValueType;
use crate::forge::view::held::ResolvedPage;
use crate::forge::view::page_call::{argument_type, misread, unpaged, whole_call, PageCall};
use crate::model::{Action, HeldView};

/// A page read, as its judge reads it: the call, and the text it stands in.
struct Read<'a> {
    call: PageCall<'a>,
    /// The whole expression, trimmed.
    written: &'a str,
    spelling: Option<&'a AttributeSpelling>,
}

impl Read<'_> {
    /// The text of the argument at `at`, and where it is written.
    fn argument(&self, at: &Range<usize>) -> (&str, Option<AttributeSpelling>) {
        let piece = self
            .spelling
            .and_then(|spelling| spelling.piece_trimmed(at.clone()));
        (&self.written[at.clone()], piece)
    }
}

impl Judge<'_> {
    /// The `<assign>` `action` judged as the read of a page of a view; `None`
    /// for one whose `expr` is no such read.
    pub(super) fn page_assign(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
    ) -> Option<Result<(), Located<ForgeError>>> {
        let read = Read {
            call: whole_call(&action.expr, self.views)?,
            written: action.expr.trim(),
            spelling: action.spellings.get("expr"),
        };
        let (Some(view), None) = (
            read.call.held.resolved.as_ref(),
            unpaged(read.call.held).as_ref(),
        ) else {
            // The view was not read from the imports, or it is one no document
            // reads a page of, which the judge of any expression says.
            return None;
        };
        let page = view.page.as_ref()?;
        Some(self.page_read(ctx, action, &read, page))
    }

    fn page_read(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        read: &Read<'_>,
        page: &ResolvedPage,
    ) -> Result<(), Located<ForgeError>> {
        self.record_reads(&action.expr);
        let refused = |at: Option<Range<usize>>, reason: String| {
            self.misread_at(
                read.call.held,
                read.written,
                (&action.expr, read.spelling),
                at,
                reason,
            )
        };
        let records = &self.scope.type_scope.records;
        let location = action.location.trim();
        let taken = self
            .scope
            .variables
            .iter()
            .find(|variable| variable.id == location)
            .and_then(|variable| variable.value_type.as_ref())
            .and_then(AlgorithmValueType::record_alias)
            .and_then(|alias| records.get(alias))
            .is_some_and(|record| record.identity == page.record.identity);
        if !taken {
            return Err(refused(
                None,
                format!(
                    "its page is a record of '{}', which `{location}` is no variable of",
                    page.record.name
                ),
            ));
        }
        let expected = page.parameters.len() + 2;
        if read.call.args.len() != expected {
            let refusal: Refusal = ExprError::ArgumentCount {
                callee: read.written[read.call.callee.clone()].to_string(),
                expected,
                actual: read.call.args.len(),
            }
            .at(Some(read.call.callee.clone()));
            return Err(Located::in_file(
                ExpressionSite::new(&action.expr, read.spelling).place(refusal),
                self.diag_label,
            ));
        }
        let (parameters, rest) = read.call.args.split_at(page.parameters.len());
        for (at, (name, ty)) in parameters.iter().zip(&page.parameters) {
            let ty = argument_type(ty, page, &self.scope.type_scope).map_err(|why| {
                refused(
                    Some(at.clone()),
                    format!("no value is given its parameter '{name}': {why}"),
                )
            })?;
            let (argument, spelling) = read.argument(at);
            self.page_argument(ctx, argument, spelling.as_ref(), &ty)?
                .map_err(|why| refused(Some(at.clone()), why))?;
        }
        let [after, limit] = rest else {
            unreachable!("the arguments were counted");
        };
        let (argument, spelling) = read.argument(after);
        self.seek_key(ctx, argument, spelling.as_ref(), page)?
            .map_err(|why| refused(Some(after.clone()), why))?;
        let (argument, spelling) = read.argument(limit);
        self.expr(
            ctx,
            argument,
            spelling.as_ref(),
            Expected::Slot(InferredType::from_sce_type(&SceType::Uint32)),
        )
        .map(|_| ())
    }

    /// The value `written` gives a parameter the machine holds in `ty`
    /// ([`argument_type`]), judged as one assigned to a variable of the type. The
    /// inner `Err` says why it is none though it is of the type: a JSON object of
    /// no schema is copied where the call is made, so it is read through no index.
    fn page_argument(
        &self,
        ctx: &TypeCtx<'_>,
        written: &str,
        spelling: Option<&AttributeSpelling>,
        ty: &ValueType,
    ) -> Result<Result<(), String>, Located<ForgeError>> {
        let (elem, optional) = match ty {
            ValueType::Optional { elem } => (&**elem, true),
            present => (present, false),
        };
        let scalar = match elem {
            ValueType::Scalar(SceType::Enum(reference)) if optional => {
                return self
                    .expr_of_optional_enum(ctx, written, spelling, &reference.alias)
                    .map(Ok);
            }
            ValueType::Scalar(SceType::Enum(reference)) => {
                return self
                    .expr_of_enum(ctx, written, spelling, &reference.alias)
                    .map(Ok);
            }
            ValueType::Scalar(scalar) => scalar.clone(),
            ValueType::Text { .. } => SceType::String,
            ValueType::Bytes { .. } => SceType::Bytes,
            ValueType::JsonObject(_) => {
                self.json_object_into(ctx, &Place::of(ty.clone()), written, spelling)?;
                return Ok(match self.taken_through_an_index(written) {
                    None => Ok(()),
                    Some(why) => Err(why),
                });
            }
            ValueType::Regexp { .. }
            | ValueType::Optional { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::Inductive { .. } => {
                unreachable!("no parameter's value is held in `{ty}`")
            }
        };
        let slot = if optional {
            InferredType::Optional(OptionalElem::of(&scalar))
        } else {
            InferredType::from_sce_type(&scalar)
        };
        self.expr(ctx, written, spelling, Expected::Slot(slot))
            .map(|_| Ok(()))
    }

    /// The seek key `written` names a page is read after: `null`, for the first
    /// page, or a place that holds a record of the view's seek key, or one that
    /// may be absent. The inner `Err` says why it is none.
    fn seek_key(
        &self,
        ctx: &TypeCtx<'_>,
        written: &str,
        spelling: Option<&AttributeSpelling>,
        page: &ResolvedPage,
    ) -> Result<Result<(), String>, Located<ForgeError>> {
        if is_null_literal(written) {
            return Ok(Ok(()));
        }
        // Its names are judged as any expression's are.
        self.expr(
            ctx,
            written,
            spelling,
            Expected::Hint(InferredType::Unknown),
        )?;
        let place = crate::forge::expr::written_place(written)
            .filter(|path| {
                !path.contains(crate::forge::value_path::ELEMENT)
                    && path != crate::forge::event_schema_check::EVENT_DATA_PATH
            })
            .and_then(|path| ctx.value_of(&path));
        let record = place.map(|place| match place.ty {
            ValueType::Optional { elem } => Place {
                ty: *elem,
                scope: place.scope,
                blob: place.blob,
            },
            ty @ (ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. }) => Place {
                ty,
                scope: place.scope,
                blob: place.blob,
            },
        });
        let scope = Some(&self.scope.type_scope);
        let sought = record
            .and_then(|record| crate::forge::value_path::record_identity(scope, &record))
            .is_some_and(|identity| identity == page.after.identity);
        Ok(sought.then_some(()).ok_or_else(|| {
            format!(
                "a page is read after `null`, or after a variable or a field of a record that \
                 holds a record of '{}', the view's seek key",
                page.after.name
            )
        }))
    }

    /// Refuse a read `expr` makes, where a value of any other place is judged,
    /// of a view that a document cannot make there.
    pub(super) fn view_misread(
        &self,
        expr: &str,
        spelling: Option<&AttributeSpelling>,
    ) -> Result<(), Located<ForgeError>> {
        let bound = |name: &str| self.loop_names.borrow().iter().any(|held| held == name);
        match misread(expr, self.views, &bound) {
            None => Ok(()),
            Some(found) => {
                let written = expr.trim();
                let read = found.at.clone().map_or(written, |at| &written[at]);
                Err(self.misread_at(found.held, read, (expr, spelling), found.at, found.reason))
            }
        }
    }

    /// The refusal of the read `read` of the view `held` holds, placed at the
    /// bytes `at` of the trimmed expression `within`, or where that is written.
    fn misread_at(
        &self,
        held: &HeldView,
        read: &str,
        (within, spelling): (&str, Option<&AttributeSpelling>),
        at: Option<Range<usize>>,
        reason: String,
    ) -> Located<ForgeError> {
        let refusal = ValidationError::ViewReadMismatch {
            variable: held.id.clone(),
            view: held.view.clone(),
            read: read.to_string(),
            reason,
        };
        Located::in_file(
            ExpressionSite::new(within, spelling)
                .locate(at)
                .place_reporting(refusal.into()),
            self.diag_label,
        )
    }
}
