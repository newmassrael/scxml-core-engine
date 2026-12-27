// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The crossing of a codec's variant as every backend that prints one reads it
//! (docs/adr/0072, amendment of 2026-12-15): the program that reads past each
//! arm a build without its feature crosses, where each arm's routine starts in
//! it, the largest body a crossing hands over, and the frame a crossed arm
//! holds in a value made by default.
//!
//! The program is printed once, here, from the imports' own models
//! ([`crate::forge::cross_plan`]); a backend writes its words as a constant
//! of the codec's unit and hands them to its runtime's one interpreter.

use std::sync::Arc;

use crate::forge::codec_size::{SizedCodec, Unbounded};
use crate::forge::cross_plan::{self, Program, Uncrossable};
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::model::{CodecEncoding, CodecModel, CodecVariant, VariantArm};

use super::ImportContext;

/// What a backend prints of the crossing of a codec's variant.
pub(crate) struct Crossing {
    /// The words of every routine the crossed arms reach.
    pub(crate) program: Program,
    /// Each crossed arm's body codec, by its alias.
    bodies: Vec<(String, Arc<SizedCodec>)>,
    /// The bits of the peeked byte the variant's tag is, where it peeks.
    peek: Option<(u32, u32)>,
    /// The most bytes a crossed body of a frame a build accepts holds, or why
    /// no number of the build bounds it.
    pub(crate) largest: Result<u64, Unbounded>,
}

impl Crossing {
    /// Where the routine of the arm whose body is imported as `alias` starts.
    pub(crate) fn routine(&self, alias: &str) -> Option<usize> {
        let (_, body) = self.bodies.iter().find(|(a, _)| a == alias)?;
        self.program.routine(&body.model.name)
    }

    /// The frame a value made by default holds where it starts at `arm`, a
    /// crossed arm, of the tag `tag`: its body's least frame, the tag where
    /// the variant peeks it from the body's header ([`cross_plan::least_frame`]).
    pub(crate) fn least(
        &self,
        m: &CodecModel,
        arm: &VariantArm,
        tag: u64,
    ) -> Result<Vec<u8>, ForgeError> {
        let Some((_, body)) = self.bodies.iter().find(|(a, _)| *a == arm.body_alias) else {
            return Err(refusal(
                m,
                &arm.body_alias,
                "it is no arm the build crosses",
            ));
        };
        let name = match self.peek {
            Some((bit, width)) => {
                Some(cross_plan::peeked_name(body, bit, width).ok_or_else(|| {
                    refusal(
                        m,
                        &arm.body_alias,
                        "no number of its first byte holds the tag its parent peeks",
                    )
                })?)
            }
            None => None,
        };
        cross_plan::least_frame(body, name.as_deref().map(|n| (n, tag)))
            .map_err(|why| uncrossable(m, &why))
    }

    /// The words, as a backend's list of integer literals.
    pub(crate) fn words_hex(&self) -> Vec<String> {
        self.program
            .words
            .iter()
            .map(|w| format!("0x{w:X}"))
            .collect()
    }
}

/// The arm a value of the variant made by default holds: the arm the document
/// marks as its default, else its first arm, else the catch-all, at tag 0 (a
/// variant with no arm names no tag, so every tag is the catch-all's).
pub(crate) fn starting_arm(v: &CodecVariant) -> Option<(&VariantArm, u64)> {
    v.arms
        .iter()
        .find(|arm| arm.is_default)
        .or_else(|| v.arms.first())
        .map(|arm| (arm, arm.value))
        .or_else(|| v.default_arm.as_ref().map(|arm| (arm, 0)))
}

/// The crossing of the variant of `m`, whose imports are `imports`; `None`
/// for a codec no build crosses an arm of. Refused where a crossed body is no
/// frame of its own the crossing can read ([`cross_plan::program`]), where
/// the codec is not laid out by position, or where an import's model is not
/// in hand.
pub(crate) fn crossing_of(
    m: &CodecModel,
    imports: &[ImportContext],
) -> Result<Option<Crossing>, ForgeError> {
    let Some(v) = &m.variant else {
        return Ok(None);
    };
    if !v.crosses_any() {
        return Ok(None);
    }
    if m.encoding != CodecEncoding::Positional {
        return Err(GenerateError::unsupported_at(
            format!(
                "codec '{}': a build crosses an arm of its variant (docs/adr/0072), and only a \
                 codec laid out by position is crossed",
                m.name
            ),
            m.source_location.clone(),
        )
        .into());
    }
    let mut bodies: Vec<(String, Arc<SizedCodec>)> = Vec::new();
    let mut largest: Result<u64, Unbounded> = Ok(0);
    for arm in v.crossed_arms() {
        if bodies.iter().any(|(alias, _)| *alias == arm.body_alias) {
            continue;
        }
        let imp = imports.iter().find(|i| i.alias == arm.body_alias);
        let Some(body) = imp.and_then(|i| i.codec_sized.clone()) else {
            return Err(refusal(
                m,
                &arm.body_alias,
                "its document was not read as a codec",
            ));
        };
        largest = match (
            largest,
            imp.and_then(|i| i.codec_largest_received_bytes.clone()),
        ) {
            (Ok(most), Some(Ok(bytes))) => Ok(most.max(bytes)),
            (Err(why), _) | (Ok(_), Some(Err(why))) => Err(why),
            (Ok(_), None) => Err(Unbounded::Unresolved {
                site: format!("arm {:#x}", arm.value),
                alias: arm.body_alias.clone(),
            }),
        };
        bodies.push((arm.body_alias.clone(), body));
    }
    let program = cross_plan::program(&bodies.iter().map(|(_, b)| b.as_ref()).collect::<Vec<_>>())
        .map_err(|why| uncrossable(m, &why))?;
    let peek = v.peek_byte.as_ref().map(|peek| {
        v.tag_flag
            .as_deref()
            .and_then(|name| peek.flags.iter().find(|d| d.name == name))
            .map_or((0, 8), |d| (d.bit, d.width))
    });
    Ok(Some(Crossing {
        program,
        bodies,
        peek,
        largest,
    }))
}

/// The refusal of a crossing of the codec `m` that `why` gives.
fn uncrossable(m: &CodecModel, why: &Uncrossable) -> ForgeError {
    GenerateError::unsupported_at(
        format!(
            "codec '{}': {why} (docs/adr/0072, amendment of 2026-12-15); read the arm in every \
             build, or give the body a frame of its own",
            m.name
        ),
        m.source_location.clone(),
    )
    .into()
}

/// The refusal of a crossing of the codec `m` at its arm of the body `alias`.
fn refusal(m: &CodecModel, alias: &str, why: &str) -> ForgeError {
    uncrossable(
        m,
        &Uncrossable {
            codec: alias.to_string(),
            why: why.to_string(),
        },
    )
}
