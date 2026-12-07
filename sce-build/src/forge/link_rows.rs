// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The rows of a link a machine receives (docs/adr/0111, D1), as both of their
//! readers hold them: the link's generation, which decodes each row's value,
//! and a machine that imports the link, which types each row's event by that
//! value.
//!
//! A row's value is the framer's decoded frame, or, where the row names
//! `decode="C"`, the value of the codec `C`, decoded from the bytes of the
//! frame after those the framer read, its flag inputs taken from the row's
//! `<sce:input>` children. Where the row names `each="F"`, every entry of the
//! list field `F` of that value is an event of its own, carrying the entry.
//! [`judge`] holds a row to the codec its value is decoded by, so the two
//! readers refuse the same rows in the same words.

use crate::forge::model::{BitSize, CodecField, FlagInput, LinkInboundEvent, LinkRowInput};

/// The codec a row's value is decoded by, as a reader of the link holds it:
/// the codec `decode` names, or the framer where the row names none.
#[derive(Debug, Clone, Copy)]
pub struct RowCodec<'c> {
    /// The alias the link imports it under.
    pub alias: &'c str,
    /// Its fields, in declaration order.
    pub fields: &'c [CodecField],
    /// The flag inputs its decode takes, in the order it takes them.
    pub flag_inputs: &'c [FlagInput],
    /// Its decode takes its variant's tag from its caller.
    pub caller_tag: bool,
}

/// A row held to the codec its value is decoded by ([`judge`]).
#[derive(Debug, Clone)]
pub struct JudgedRow<'r> {
    /// The list field each entry of which is an event, where the row names one.
    pub each: Option<&'r CodecField>,
    /// The `<sce:input>` bound to each flag input of the codec, in the order
    /// its decode takes them.
    pub inputs: Vec<&'r LinkRowInput>,
}

/// Hold `row` to `codec`, the codec its value is decoded by: its decode takes
/// no tag from its caller, the row binds every flag input it takes and none it
/// does not, and `each` names a list field every value holds. The refusal is
/// the clause a reader places after the row it names.
pub fn judge<'r>(row: &'r LinkInboundEvent, codec: &RowCodec<'r>) -> Result<JudgedRow<'r>, String> {
    if codec.caller_tag {
        return Err(format!(
            "the codec '{}' takes its variant's tag from its caller, and a row hands its \
             decode the bytes and the row's inputs alone",
            codec.alias
        ));
    }
    let mut inputs = Vec::with_capacity(codec.flag_inputs.len());
    for input in codec.flag_inputs {
        match row.inputs.iter().find(|bound| bound.name == input.name) {
            Some(bound) => inputs.push(bound),
            None => {
                return Err(format!(
                    "the codec '{}' takes the flag input '{}', and the row binds it no \
                     <sce:input name=\"{}\" expr=\"...\"/>",
                    codec.alias, input.name, input.name
                ))
            }
        }
    }
    if let Some(unknown) = row.inputs.iter().find(|bound| {
        !codec
            .flag_inputs
            .iter()
            .any(|input| input.name == bound.name)
    }) {
        let taken: Vec<&str> = codec
            .flag_inputs
            .iter()
            .map(|input| input.name.as_str())
            .collect();
        return Err(format!(
            "its <sce:input name=\"{}\"> names no flag input of the codec '{}', which takes {}",
            unknown.name,
            codec.alias,
            if taken.is_empty() {
                "none".to_string()
            } else {
                taken.join(", ")
            }
        ));
    }
    let each = match row.each.as_deref() {
        None => None,
        Some(name) => {
            let field = codec
                .fields
                .iter()
                .find(|field| field.id == name)
                .ok_or_else(|| {
                    format!(
                        "each=\"{name}\" names no field of the codec '{}'",
                        codec.alias
                    )
                })?;
            if !matches!(field.bit_size, BitSize::Repeat { .. }) {
                return Err(format!(
                    "each=\"{name}\" names a field of the codec '{}' that is no list: each \
                     names an <sce:repeat> field, every entry of which is an event",
                    codec.alias
                ));
            }
            if field.present_if.is_some() {
                return Err(format!(
                    "each=\"{name}\" names a list of the codec '{}' that a value may not \
                     hold (sce:present-if): each names a list every value holds",
                    codec.alias
                ));
            }
            Some(field)
        }
    };
    Ok(JudgedRow { each, inputs })
}
