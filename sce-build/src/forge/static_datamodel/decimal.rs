// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The judge of a decimal a statechart's `<send>` carries into a field of an
//! event's schema (docs/adr/0162, D5 and D9).
//!
//! A decimal crosses as its canonical text, which is a text of the field's
//! type: `2.5` of a `decimal(2, 1)` is `"2.50"` in a field of
//! `decimal(9, 2)`. So the value is brought to the field's type where it is
//! written, and is held here to the values that type has.

use super::{Judge, ScopedNames, WireParam};
use crate::forge::error::{ForgeError, Located};
use crate::forge::expr::decimal::decimal_of_integer;
use crate::forge::expr::Expected;
use crate::forge::types::{InferredType, TypeCtx};
use crate::forge::value_type::{fits, DecimalType, ValueType};
use crate::model::Action;

/// The decimal a value of `ty` is one of, seen through a value that may be
/// absent: a decimal's own type, and that of an integer of a declared width.
/// `None` for a value of any other type, and for `null`.
fn decimal_of(ty: InferredType) -> Option<DecimalType> {
    match ty.unwrap_optional().strip_quantity() {
        InferredType::Decimal(decimal) => Some(decimal),
        InferredType::Int { signed, bits } => decimal_of_integer(signed, bits),
        // An integer of no declared width is a length, which no lane holds in
        // more than 64 bits; a literal took the field's type where it landed.
        InferredType::UntypedInt => decimal_of_integer(false, 64),
        _ => None,
    }
}

impl Judge<'_> {
    /// A pair of a `<send>` that gives a field of a decimal, or of one that may
    /// be absent, where this document imports the schema of the event. The field
    /// is the place the value lands in, so an expression of it is judged as one
    /// an `<assign>` to a variable of the field's type takes: a literal is held
    /// to it by its value, and a value that would be rounded is refused by the
    /// name of the operation that says how. A value whose type holds more
    /// integer digits than the field is refused too, as an integer wider than
    /// its field is: the narrowing is the sender's to write, where it can fail.
    /// `false` for a pair of any other field.
    pub(super) fn decimal_param(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        param: &WireParam<'_>,
        state: &str,
    ) -> Result<bool, Located<ForgeError>> {
        if param.written.trim().is_empty() {
            return Ok(false);
        }
        let Some((schema, field)) =
            self.declared_field(&action.event, param.name)
                .filter(|(_, field)| {
                    let present = field.ty.optional_elem().unwrap_or(&field.ty);
                    present.decimal().is_some()
                })
        else {
            return Ok(false);
        };
        if param.is_static_literal {
            return Err(self.misfit(
                &field.ty,
                InferredType::Str.describe(),
                param.written,
                param.spelling,
            ));
        }
        let want = InferredType::of_value(&field.ty);
        let given = self.expr(ctx, param.written, param.spelling, Expected::Slot(want))?;
        let past = decimal_of(given).is_some_and(|given| {
            let names = ScopedNames {
                from: None,
                to: None,
            };
            let present = field.ty.optional_elem().unwrap_or(&field.ty);
            fits(&ValueType::Decimal(given), present, &names).is_err()
        });
        if !past {
            return Ok(true);
        }
        let at = param.location();
        Err(self.rule_at(
            param.construct(&format!("<send event=\"{}\">", action.event)),
            &format!(
                "the schema `{}` this document declares `{}` by reads it as its field `{}`, a \
                 `{}`, and the value is {}, which has more digits before the point than the \
                 field holds: assign it to a variable of the field's type, where one past it \
                 fails as error.execution, and send that variable",
                schema.name,
                action.event,
                param.name,
                field.ty,
                given.describe()
            ),
            at.as_ref().and_then(|at| at.line),
            at.as_ref().and_then(|at| at.col),
            state,
            param.written.trim(),
        ))
    }
}
