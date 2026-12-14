// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The admission of each chain of a codec that states which entries it admits,
//! and the admission sets its document names, as a backend that judges a chain
//! in the walk of its read prints them (docs/adr/0229): one reading of the
//! document, the identities whole as [`super::resolve_chain_admission`] reads
//! them, from which each such backend spells its constants. The Rust backend
//! prints the same facts through its scan tables (docs/adr/0199, 0225).

use super::{resolve_chain_admission, AdmissionSpans, ImportContext};
use crate::forge::model::{BitSize, CodecField, CodecModel};

/// The admission of one chain of a codec ([`chain_plans`]).
pub(crate) struct ChainPlan<'m, 'i> {
    /// The chain.
    pub(crate) field: &'m CodecField,
    /// The import of the codec the chain's entries are.
    pub(crate) entry: &'i ImportContext,
    /// Where the admission reads an entry, and the identities it knows, whole
    /// and ascending.
    pub(crate) spans: AdmissionSpans,
    /// Each known identity whose body a codec of the document reads
    /// (docs/adr/0199, D4), in the order of [`AdmissionSpans::known`].
    pub(crate) bodies: Vec<KnownBody<'i>>,
    /// Each known identity whose entry the value keeps by name
    /// (`<sce:known keep>`, docs/adr/0180, D6), in the order the document
    /// states them.
    pub(crate) keeps: Vec<KeptIdentity>,
}

/// A known identity whose body a codec reads ([`ChainPlan::bodies`],
/// [`SetBodyPlan`]).
pub(crate) struct KnownBody<'i> {
    /// The identity, whole.
    pub(crate) id: u64,
    /// The import of the codec the body is read by.
    pub(crate) codec: &'i ImportContext,
}

/// A known identity whose entry the value keeps by name ([`ChainPlan::keeps`]).
pub(crate) struct KeptIdentity {
    /// The name the entry is kept by.
    pub(crate) keep: String,
    /// The identity, whole.
    pub(crate) id: u64,
    /// The build feature the identity is known under, `None` where every build
    /// knows it.
    pub(crate) feature: Option<String>,
}

impl ChainPlan<'_, '_> {
    /// The bit of an entry's identifier carrier that marks it mandatory.
    pub(crate) fn mandatory_mask(&self) -> u64 {
        1u64.checked_shl(self.spans.mandatory).unwrap_or(0)
    }

    /// The bits of the carrier the chain reserves a value of, and that value
    /// where it lies (docs/adr/0199, D2); both zero where it reserves none.
    pub(crate) fn reserved_mask_bits(&self) -> (u64, u64) {
        self.spans.reserved.map_or((0, 0), |reserved| {
            (
                crate::forge::codec_constraints::flag_bits(reserved.bit, reserved.width),
                reserved.value.checked_shl(reserved.bit).unwrap_or(0),
            )
        })
    }

    /// The byte of an entry its body starts at: the bytes of the identifier
    /// carrier (docs/adr/0199, D4), zero where no body is read.
    pub(crate) fn body_at(&self) -> u32 {
        self.spans.body_at.unwrap_or(0)
    }
}

/// An admission set the document names (docs/adr/0199, D1; [`set_plans`]).
pub(crate) struct SetPlan<'m, 'i> {
    /// The set's name.
    pub(crate) name: &'m str,
    pub(crate) refuse_unknown_mandatory: bool,
    pub(crate) refuse_reserved: bool,
    pub(crate) refuse_unread_body: bool,
    /// Each body it reads by a codec of its own (amendment of 2026-12-10).
    pub(crate) bodies: Vec<SetBodyPlan<'m, 'i>>,
}

/// A body an admission set reads by a codec of its own ([`SetPlan::bodies`]).
pub(crate) struct SetBodyPlan<'m, 'i> {
    /// The chain of the document that knows the identity.
    pub(crate) chain: &'m str,
    /// The identity, whole, and the codec that reads its body.
    pub(crate) body: KnownBody<'i>,
}

/// The import of the codec `alias` names.
fn codec_import<'i>(imports: &'i [ImportContext], alias: &str) -> Option<&'i ImportContext> {
    imports
        .iter()
        .find(|i| i.alias == alias && i.kind == "codec")
}

/// The admission of the chain `f` of a codec whose imports are `imports`, or
/// `None` where it states none or the validator refuses it.
pub(crate) fn chain_plan<'m, 'i>(
    f: &'m CodecField,
    imports: &'i [ImportContext],
) -> Option<ChainPlan<'m, 'i>> {
    let BitSize::TlvChain {
        admission: Some(admission),
        entry_id: Some(identifier),
        ..
    } = &f.bit_size
    else {
        return None;
    };
    let entry = codec_import(imports, f.tlv_chain_body_alias.as_deref()?)?;
    let spans = resolve_chain_admission(identifier, admission, &entry.codec_fields).ok()?;
    let bodies = spans
        .known
        .iter()
        .filter_map(|known| {
            let codec = codec_import(imports, known.body.as_deref()?)?;
            Some(KnownBody {
                id: known.id,
                codec,
            })
        })
        .collect();
    let keeps = admission
        .known
        .iter()
        .filter_map(|known| {
            Some(KeptIdentity {
                keep: known.keep.clone()?,
                id: spans.whole(known.id, known.mandatory),
                feature: known.feature.clone(),
            })
        })
        .collect();
    Some(ChainPlan {
        field: f,
        entry,
        spans,
        bodies,
        keeps,
    })
}

/// The admission of each chain of `m` that states one, in wire order.
pub(crate) fn chain_plans<'m, 'i>(
    m: &'m CodecModel,
    imports: &'i [ImportContext],
) -> Vec<ChainPlan<'m, 'i>> {
    m.fields
        .iter()
        .filter_map(|f| chain_plan(f, imports))
        .collect()
}

/// Each admission set the document of `m` names, in the order it names them,
/// each body it reads by a codec of its own resolved against `chains`, the
/// admissions of `m`'s chains ([`chain_plans`]).
pub(crate) fn set_plans<'m, 'i>(
    m: &'m CodecModel,
    imports: &'i [ImportContext],
    chains: &[ChainPlan<'m, 'i>],
) -> Vec<SetPlan<'m, 'i>> {
    m.admission_sets
        .iter()
        .map(|set| SetPlan {
            name: &set.name,
            refuse_unknown_mandatory: set.refuse_unknown_mandatory,
            refuse_reserved: set.refuse_reserved,
            refuse_unread_body: set.refuse_unread_body,
            bodies: set
                .bodies
                .iter()
                .filter_map(|body| {
                    let chain = chains.iter().find(|c| c.field.id == body.chain)?;
                    let BitSize::TlvChain {
                        admission: Some(admission),
                        ..
                    } = &chain.field.bit_size
                    else {
                        return None;
                    };
                    let known = admission.known.iter().find(|k| k.id == body.id)?;
                    Some(SetBodyPlan {
                        chain: &chain.field.id,
                        body: KnownBody {
                            id: chain.spans.whole(known.id, known.mandatory),
                            codec: codec_import(imports, &body.codec)?,
                        },
                    })
                })
                .collect(),
        })
        .collect()
}
